//! Automatic completion of an AI card: its final result is recorded, every planned result is
//! delivered, and every acceptance condition it still has is checked.

use chrono::{DateTime, Utc};

use crate::business::decisions::record::QaIndex;
use crate::business::store::FileStore;
use crate::business::store::frontmatter;
use crate::business::store::ops::HistoryKind;
use crate::business::store::ops::{Transition, lane_end, lock_project, stamp, transition_event};
use crate::business::store::reader;
use crate::domain::{Column, ProjectId, ResultKind, RunState, TaskResult};
use crate::error::CliError;

const AUTO_DONE_REASON: &str =
    "The final result was recorded and every planned result was delivered.";

impl FileStore {
    /// Complete every eligible task in every project. Used before the serve
    /// publishes its first snapshot, so existing work is reconciled on startup.
    pub(crate) fn auto_complete_all(&self, now: DateTime<Utc>) -> Result<bool, CliError> {
        let mut changed = false;
        for project in self.projects()? {
            changed |= self.auto_complete_project(&project.id, now)?;
        }
        Ok(changed)
    }

    /// Recheck the latest task files while holding the project write lock.
    /// Invalid or ineligible tasks are left alone; moving a task to Done makes
    /// subsequent watch notifications idempotent.
    pub(crate) fn auto_complete_project(
        &self,
        project: &ProjectId,
        now: DateTime<Utc>,
    ) -> Result<bool, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let mut changed = false;
        // A task that waits for answers is not completed. The index is read once under the lock.
        let index = QaIndex::load(shared, &project_dir)?;

        for id in reader::task_ids(&project_dir)? {
            changed |= self.auto_complete_locked(project, &project_dir, &index, id, now)?;
        }
        Ok(changed)
    }

    /// [`auto_complete_project`](Self::auto_complete_project) for one task: the run that follows a
    /// final result the command line recorded, so the card is Done when the command answers,
    /// without waiting for the serve. Other cards are left to the serve.
    ///
    /// Moving the card to Done is the board's rule applied to a result already accepted, not a
    /// change the calling session makes, so the session write guard does not apply to it.
    pub(crate) fn auto_complete_task(
        &self,
        project: &ProjectId,
        id: i64,
        now: DateTime<Utc>,
    ) -> Result<bool, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let index = QaIndex::load(shared, &project_dir)?;
        let _exempt = crate::business::store::ops::assignment::exempt();
        self.auto_complete_locked(project, &project_dir, &index, id, now)
    }

    /// Reconcile one task's direct edits and complete it when it is eligible. The caller holds
    /// the project lock. Returns whether anything was saved.
    fn auto_complete_locked(
        &self,
        project: &ProjectId,
        project_dir: &std::path::Path,
        index: &QaIndex,
        id: i64,
        now: DateTime<Utc>,
    ) -> Result<bool, CliError> {
        let shared = self.shared_dir();
        let project_dir = project_dir.to_path_buf();
        let mut changed = false;
        {
            // Reconcile direct edits before considering automatic completion.
            let dir = crate::business::store::layout::task_dir(&project_dir, id);
            let meta_path = crate::business::store::layout::task_json(&dir);
            let md_path = crate::business::store::layout::task_md(&dir);
            let Some(mut metadata) = std::fs::read(&meta_path).ok().and_then(|bytes| {
                serde_json::from_slice::<crate::business::store::model::TaskMetadata>(&bytes).ok()
            }) else {
                return Ok(changed);
            };
            let Ok(markdown) = std::fs::read(&md_path) else {
                return Ok(changed);
            };
            let exact_digest = crate::business::store::ops::save::content_digest(&markdown);
            let mismatched = metadata
                .content_digest
                .as_ref()
                .is_some_and(|digest| *digest != exact_digest);
            if mismatched {
                let Ok(task) = reader::read_task_strict(shared, project, id) else {
                    return Ok(changed);
                };
                crate::business::store::ops::save_task_planning(shared, &project_dir, &task)?;
                changed = true;
            } else if metadata.acceptance_digest.is_none()
                && let Some(digest) =
                    crate::business::store::ops::save::acceptance_digest(&markdown)
            {
                // A task the board never saved is registered here, and only once it is loaded:
                // with at least one valid acceptance condition.
                if reader::read_task_strict(shared, project, id).is_err()
                    || (metadata.content_digest.is_none()
                        && reader::read_task_lenient(shared, project, id).is_err())
                {
                    return Ok(changed);
                }
                // Bootstrapping a legacy task only changes task.json. Rewriting TASK.md here
                // would change its modification time and make an unchanged task look edited.
                metadata.content_digest = Some(exact_digest);
                metadata.acceptance_digest = Some(digest);
                crate::business::store::ops::save::save_task_metadata_only(
                    shared,
                    &project_dir,
                    id,
                    &metadata,
                )?;
                changed = true;
            }
            let Ok(loaded) = reader::read_task_lenient(shared, project, id) else {
                return Ok(changed);
            };
            let view = loaded.view;
            if view.description.as_bytes() != markdown
                || view.assignee != crate::domain::Assignee::Ai
                || view.external_edit
                || view.draft.is_some()
                || view.archived_at.is_some()
                || !matches!(view.task_status, Column::Todo | Column::Doing)
                || index.is_waiting(&view.question_ids, view.questions_error)
                || view.acceptance_error
                || view.result_plans_error
                || view.acceptance.iter().any(|item| !item.done)
                || !results_arrived(
                    &view.results,
                    view.result_plans.iter().map(|view| view.plan.id.as_str()),
                )
            {
                return Ok(changed);
            }

            // Re-read under the lock rather than relying on a prior snapshot.
            let Ok(mut task) = reader::read_task_strict(shared, project, id) else {
                return Ok(changed);
            };
            let text = match reader::read_body(shared, project, id) {
                Ok(text) => text,
                Err(_) => return Ok(changed),
            };
            let parsed = frontmatter::parse(&text);
            let (plans, plans_defects) = frontmatter::result_plans_of(&text, true);
            if text.as_bytes() != markdown
                || task.history != view.history
                || task.planned_version != view.planned_version
                || !parsed.defects.is_empty()
                || parsed.acceptance.iter().any(|item| !item.done)
                || !plans_defects.is_empty()
                || !results_arrived(&task.results, plans.iter().map(|plan| plan.id.as_str()))
                || task.assignee != crate::domain::Assignee::Ai
                || task.external_edit
                || task.draft.is_some()
                || task.archived_at.is_some()
                || !matches!(task.task_status, Column::Todo | Column::Doing)
            {
                return Ok(changed);
            }

            let at = stamp(now);
            let position = lane_end(shared, project, Column::Done)?;
            let next_state = RunState::Idle;
            let event = transition_event(Transition {
                language: self.history_language(project, &task)?,
                kind: HistoryKind::Lane,
                reason: Some(self.history_language(project, &task)?.text(
                    AUTO_DONE_REASON,
                    "最終の成果を記録し、予約した成果がすべて届きました。",
                )),
                from_task: Some(task.task_status),
                to_task: Column::Done,
                from_agent: Some(task.agent_status),
                to_agent: next_state,
                at,
            })?;
            if task.agent_status != next_state {
                task.agent_status_changed_at = at;
            }
            task.task_status = Column::Done;
            task.task_status_changed_at = at;
            task.agent_status = next_state;
            task.position = position;
            task.updated_at = at;
            task.history.push(event);
            match self.save_done_task(project, &project_dir, &mut task, now, Some(&markdown)) {
                Ok(()) => {}
                Err(CliError::TaskDocumentChanged { .. }) => return Ok(changed),
                Err(error) => return Err(error),
            }
            changed = true;
        }
        Ok(changed)
    }
}

/// Whether a final result is recorded and every plan in `plan_ids` is delivered by a result.
/// A task with no plans needs only the final result.
pub(crate) fn results_arrived<'a>(
    results: &[TaskResult],
    plan_ids: impl IntoIterator<Item = &'a str>,
) -> bool {
    results.iter().any(|r| r.kind == ResultKind::Final)
        && plan_ids
            .into_iter()
            .all(|id| results.iter().any(|r| r.plan_id.as_deref() == Some(id)))
}

#[cfg(test)]
mod release_tests;
#[cfg(test)]
mod tests;
