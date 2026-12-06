//! Recording the results delivered to the requester.
//!
//! A result is a short summary, optionally with images and a link, stored in
//! the task's `task.json` as one entry of `results`. Recording one is a work
//! note: it changes neither the lane nor the run state, and the agent goes on.
//!
//! The entry's `key` makes a retry safe. The key is given with `--key` or, by
//! default, derived from the content (kind, summary, link, and the images'
//! bytes in order), so a retry of the same delivery finds the entry that exists and
//! changes nothing. A save that fails writes no entry and leaves no image file.

use std::path::Path;

use chrono::{DateTime, Utc};

use super::final_gate::{self, Candidate};
use super::result_record::{
    Source, bind_plan, history_text, published_summary, remove_files, store_images,
};
use super::result_text::{
    clean_key, clean_link, clean_text, clean_title, content_key, invalid, same_images,
    undelivered_plans,
};
use crate::business::store::FileStore;
use crate::business::store::frontmatter::ResultPlan;
use crate::business::store::model::{HistoryRecord, TaskView};
use crate::business::store::ops::{lock_project, save_task, stamp};
use crate::business::store::reader;
use crate::business::tasks::view;
use crate::domain::{Actor, Attachment, AttachmentInput, Draft, ProjectId, ResultKind, TaskResult};
use crate::error::CliError;
use crate::foundation::text::derive_result_title;

/// The most results one task keeps.
pub const MAX_RESULTS: usize = 100;
/// The longest summary or link, in characters.
pub const MAX_RESULT_TEXT_CHARS: usize = 2_000;
/// The longest explicit key, in characters.
pub const MAX_RESULT_KEY_CHARS: usize = 64;
/// The most images one result holds.
pub const MAX_RESULT_IMAGES: usize = 20;

/// The line that states a publication in a result's summary; the release document reads it.
pub const PUBLISHED_PREFIX: &str = "Published:";

/// What the agent delivers.
#[derive(Debug, Clone)]
pub struct ResultInput {
    pub kind: ResultKind,
    /// The heading; `None` derives it from the first sentence of the summary.
    pub title: Option<String>,
    pub summary: String,
    pub link: Option<String>,
    /// The images to attach in order, each with a new attachment ID.
    pub images: Vec<AttachmentInput>,
    /// An explicit key for retries; `None` derives it from the content.
    pub key: Option<String>,
    /// The version this result records the publication of. It needs a link and is a
    /// progress result; it is the one result a Done task still takes.
    pub published: Option<String>,
    /// The result plan (`RP-<n>`) of the task this result delivers. The plan's content is the
    /// default summary and title; a final plan makes the result final, and `kind: Final` with an
    /// intermediate plan is refused. Cannot be combined with `published`.
    pub plan: Option<String>,
}

/// The outcome of recording a result.
#[derive(Debug, Clone)]
pub struct RecordedResult {
    pub result: TaskResult,
    /// The images of the result in order; empty when it has none.
    pub attachments: Vec<Attachment>,
    /// `false` when the key already existed and nothing was written.
    pub created: bool,
    /// The planned results no saved result delivers yet, after this record. A final result does
    /// not complete the task while this is not empty.
    pub remaining_plans: Vec<ResultPlan>,
    pub task: TaskView,
}

impl FileStore {
    /// Record a result on a task, from the agent side (the CLI). A task that is
    /// archived, a draft, or Done refuses it, as for any agent change, except
    /// that a retry of a result that was already recorded succeeds quietly and
    /// the first final result and a publication record may be added to a Done task.
    ///
    /// A final result of an AI card that still has unmet acceptance conditions is held, not
    /// recorded: the board files a question for the person and this returns
    /// `FinalResultHeld` (see `final_gate`).
    pub fn add_result(
        &self,
        project: &ProjectId,
        id: i64,
        input: ResultInput,
        now: DateTime<Utc>,
    ) -> Result<RecordedResult, CliError> {
        let shared = self.shared_dir();
        let (project_dir, lock) = lock_project(shared, project)?;
        let stale = (input.kind == ResultKind::Final)
            .then(|| final_gate::stale_question(shared, project, &project_dir, id))
            .flatten();
        match self.add_result_locked(project, &project_dir, id, input, now, Source::Agent) {
            Err(CliError::FinalResultHeld {
                id, question_id, ..
            }) if question_id.is_empty() => {
                drop(lock);
                Err(self.held_after_filing(project, id, now))
            }
            Ok(recorded) => {
                drop(lock);
                if let Some(question) = stale {
                    // The conditions were met after the question was filed: it is moot.
                    let _ = self.withdraw_message(project, &question, Actor::Ai, now);
                }
                Ok(recorded)
            }
            other => other,
        }
    }

    /// [`add_result`](Self::add_result) for a caller that holds the project lock.
    pub(in crate::business) fn add_result_locked(
        &self,
        project: &ProjectId,
        project_dir: &Path,
        id: i64,
        input: ResultInput,
        now: DateTime<Utc>,
        source: Source<'_>,
    ) -> Result<RecordedResult, CliError> {
        let shared = self.shared_dir();
        let mut task = reader::read_task_strict(shared, project, id)?;
        let _exempt =
            matches!(source, Source::Held(_)).then(crate::business::store::ops::assignment::exempt);
        if matches!(source, Source::Agent) {
            crate::business::store::ops::assignment::ensure_session_may_write(
                shared,
                project_dir,
                &task,
            )?;
        }
        let (plan, kind) = bind_plan(shared, project, id, &task.results, &input)?;
        let plan_id = plan.as_ref().map(|p| p.id.clone());

        let given_summary = match (&plan, input.summary.trim().is_empty()) {
            (Some(plan), true) if input.plan.is_some() => plan.content.as_str(),
            _ => input.summary.as_str(),
        };
        let mut summary = clean_text("summary", given_summary)?;
        let link = input.link.as_deref().map(clean_link).transpose()?;
        let published = input.published.is_some();
        if let Some(version) = input.published.as_deref() {
            summary = published_summary(version, link.as_deref(), kind, &summary)?;
        }
        let title = match (input.title.as_deref(), &plan) {
            (Some(title), _) => clean_title(title)?,
            (None, Some(plan)) if input.plan.is_some() => derive_result_title(&plan.content),
            (None, _) => derive_result_title(&summary),
        };
        if input.images.len() > MAX_RESULT_IMAGES {
            return Err(invalid(
                "file",
                &format!("A result holds at most {MAX_RESULT_IMAGES} images."),
            ));
        }
        let key = match input.key.as_deref() {
            Some(key) => clean_key(key)?,
            // The key follows the plan the caller named, not one the store bound, so a retry of
            // the same `--final` finds its record even after the plan is delivered.
            None => content_key(
                kind,
                &summary,
                link.as_deref(),
                &input.images,
                input.plan.as_deref().and(plan_id.as_deref()),
            ),
        };

        if let Some(existing) = task.results.iter().find(|r| r.key == key) {
            let same_image = same_images(&task, project_dir, id, existing, &input.images);
            let held_replay = matches!(source, Source::Held(_));
            if existing.kind != kind
                || (input.plan.is_some() && existing.plan_id != plan_id)
                || existing.summary != summary
                || existing.link != link
                || existing.title != title
                || (!same_image && !held_replay)
            {
                return Err(invalid("key", "This key was used for a different result."));
            }
            let attachments = existing
                .image_ids()
                .iter()
                .filter_map(|a| task.attachments.iter().find(|x| x.id == *a))
                .cloned()
                .collect();
            return Ok(RecordedResult {
                result: existing.clone(),
                attachments,
                created: false,
                remaining_plans: undelivered_plans(shared, project, id, &task.results),
                task: view(shared, project, id)?,
            });
        }

        if let Some(plan_id) = &plan_id
            && let Some(delivered) = task
                .results
                .iter()
                .find(|r| r.plan_id.as_deref() == Some(plan_id.as_str()))
        {
            return Err(CliError::ResultPlanDelivered {
                id,
                plan: plan_id.clone(),
                version: delivered.version,
            });
        }
        if task.archived_at.is_some() {
            return Err(CliError::TaskArchived { id });
        }
        // A final result may still be recorded on a Done task that has none: automatic Done
        // can happen before the agent writes it.
        let late_final =
            kind == ResultKind::Final && !task.results.iter().any(|r| r.kind == ResultKind::Final);
        if !late_final && !published {
            crate::domain::ensure_ai_task_not_done(task.id, task.task_status, Actor::Ai)?;
        }
        if task.draft == Some(Draft::Human) {
            return Err(CliError::TaskIsDraft { id });
        }
        if task.results.len() >= MAX_RESULTS {
            return Err(invalid(
                "results",
                &format!("A task keeps at most {MAX_RESULTS} results."),
            ));
        }

        let at = stamp(now);
        if kind == ResultKind::Final && !published && matches!(source, Source::Agent) {
            let held = Candidate {
                title: &title,
                summary: &summary,
                link: link.as_deref(),
                key: &key,
                plan: plan_id.as_deref(),
            };
            final_gate::hold_if_unmet(shared, project_dir, &mut task, held, &input.images, at)?;
        }
        let language = self.history_language(project, &task)?;
        let (attachments, written) = match source {
            Source::Held(ids) => {
                let kept = ids
                    .iter()
                    .filter_map(|a| task.attachments.iter().find(|x| x.id == *a))
                    .cloned()
                    .collect();
                (kept, Vec::new())
            }
            Source::Agent => store_images(shared, project_dir, &mut task, &input.images, at)?,
        };

        let version = task.results.iter().map(|r| r.version).max().unwrap_or(0) + 1;
        let result = TaskResult {
            version,
            key,
            kind,
            title,
            summary,
            attachment_id: None,
            attachment_ids: Vec::new(),
            link,
            plan_id: plan_id.clone(),
            at,
        }
        .with_images(attachments.iter().map(|a| a.id.clone()).collect());
        let reason = history_text(&result, plan_id.as_deref(), language);
        task.results.push(result.clone());
        task.history.push(HistoryRecord {
            at,
            reason,
            by: crate::business::store::writer::by(),
        });
        task.updated_at = at;
        if let Err(error) = save_task(shared, project_dir, &task) {
            remove_files(written);
            return Err(error);
        }
        Ok(RecordedResult {
            remaining_plans: undelivered_plans(shared, project, id, &task.results),
            result,
            attachments,
            created: true,
            task: view(shared, project, id)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    /// The key as it was computed when a result held at most one image.
    fn legacy_key(summary: &str, link: Option<&str>, image: Option<&[u8]>) -> String {
        let mut hash = Sha256::new();
        hash.update(b"progress");
        for part in [Some(summary), link] {
            hash.update([0]);
            hash.update(part.unwrap_or("").as_bytes());
        }
        hash.update([0]);
        if let Some(bytes) = image {
            hash.update(Sha256::digest(bytes));
        }
        hash.finalize()[..16]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn input(bytes: &[u8]) -> AttachmentInput {
        AttachmentInput {
            id: String::new(),
            name: String::new(),
            bytes: bytes.to_vec(),
        }
    }

    #[test]
    fn keys_of_results_with_no_image_or_one_image_are_unchanged() {
        let none = content_key(ResultKind::Progress, "S", Some("L"), &[], None);
        assert_eq!(none, legacy_key("S", Some("L"), None));
        let one = content_key(ResultKind::Progress, "S", None, &[input(b"abc")], None);
        assert_eq!(one, legacy_key("S", None, Some(b"abc")));
    }

    #[test]
    fn keys_of_several_images_depend_on_their_order() {
        let ab = content_key(
            ResultKind::Progress,
            "S",
            None,
            &[input(b"a"), input(b"b")],
            None,
        );
        let ba = content_key(
            ResultKind::Progress,
            "S",
            None,
            &[input(b"b"), input(b"a")],
            None,
        );
        assert_ne!(ab, ba);
    }
}
