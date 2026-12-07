//! Task operations: creation, title and body edits, the draft flag, archive,
//! restore, and deletion of an archived task.

mod archive;
mod create;
mod create_with;
pub(super) use create::{NewTaskFields, new_task_file, new_task_markdown};
mod delete;
mod draft;
mod edit;
mod edit_draft;
mod edit_images;
mod move_card;
mod ready;
mod request_create;
mod saved;
mod send;
mod send_group;

pub use create_with::TaskCreate;
pub use delete::DeleteScope;
pub use edit::{EditTarget, EditText, TaskEdit};
pub use edit_images::ImageChanges;
pub use send::EpicSent;
pub use send_group::GroupSent;

use std::path::Path;

use chrono::{DateTime, Utc};

use crate::business::store::FileStore;
use crate::business::store::model::{Decision, HistoryRecord, TaskView};
use crate::business::store::ops::{lock_project, save_task, stamp};
use crate::business::store::reader;
use crate::domain::{Actor, Changed, Column, ProjectId, normalize_and_validate_description};
use crate::error::CliError;

/// The description as it is stored: CRLF folded to LF, and at most 50,000 characters of Markdown body. The
/// frontmatter is not counted, because the editor counts only the body.
fn normalize_description(value: &str) -> Result<String, CliError> {
    let normalized = value.replace("\r\n", "\n");
    let body = crate::business::store::frontmatter::parse(&normalized).body;
    normalize_and_validate_description(&body)?;
    Ok(normalized)
}

/// The task's view after a change, read back from the files.
pub(in crate::business) fn view(
    shared: &Path,
    project: &ProjectId,
    id: i64,
) -> Result<TaskView, CliError> {
    reader::read_task_locked(shared, project, id)
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl FileStore {
    /// Clear the human-review marker after the person confirms the current task file.
    pub fn confirm_external_edit(
        &self,
        project: &ProjectId,
        id: i64,
        expected_document_version: &str,
    ) -> Result<TaskView, CliError> {
        let shared = self.shared_dir();
        let (project_dir, lock) = lock_project(shared, project)?;
        let task = reader::read_task_strict(shared, project, id)?;
        crate::business::store::ops::save::confirm_external_edit(
            shared,
            &project_dir,
            project,
            &task,
            expected_document_version,
        )?;
        drop(lock);
        self.auto_complete_project(project, crate::clock::now())?;
        self.task(project, id)
    }

    /// Record a decision of sleep mode in the task history: who decided, the question, the
    /// choice, why, and what it rests on.
    pub fn add_decision(
        &self,
        project: &ProjectId,
        id: i64,
        decision: &Decision,
        now: DateTime<Utc>,
    ) -> Result<TaskView, CliError> {
        let task = reader::read_task_strict(self.shared_dir(), project, id)?;
        let language = self.history_language(project, &task)?;
        let by = one_line(&decision.decided_by);
        let question = one_line(&decision.question);
        let choice = one_line(&decision.choice);
        let why = one_line(&decision.reason);
        let basis_en = decision
            .basis
            .iter()
            .map(|b| one_line(b))
            .collect::<Vec<_>>()
            .join("; ");
        let basis_ja = decision
            .basis
            .iter()
            .map(|b| one_line(b))
            .collect::<Vec<_>>()
            .join("、");
        let english = format!(
            "Decided in sleep mode by {by}. Question: {question} Choice: {choice} Reason: {why} Basis: {basis_en}."
        );
        let japanese = format!(
            "スリープモード中に{by}が判断しました。質問: {question} 選んだ案: {choice} 理由: {why} 根拠: {basis_ja}。"
        );
        let reason = language.text(&english, &japanese).to_owned();
        self.add_history(project, id, Some(&reason), now)
    }

    /// Append a note the board writes, in the language of the task's history.
    ///
    /// The board is not the AI: its notes reach a card a person has already moved to
    /// Done. An archived card, a person's draft, and a card that is gone take no note,
    /// and come back as `Ok(None)`, so a caller can tell a skipped note from a failure.
    pub fn add_board_history(
        &self,
        project: &ProjectId,
        id: i64,
        english: &str,
        japanese: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<TaskView>, CliError> {
        let skipped = |error: &CliError| {
            matches!(
                error,
                CliError::TaskArchived { .. }
                    | CliError::TaskIsDraft { .. }
                    | CliError::TaskNotFound { .. }
            )
        };
        let task = match reader::read_task_strict(self.shared_dir(), project, id) {
            Ok(task) => task,
            Err(error) if skipped(&error) => return Ok(None),
            Err(error) => return Err(error),
        };
        let language = self.history_language(project, &task)?;
        let reason = language.text(english, japanese).to_owned();
        match self.append_history(project, id, Some(&reason), now, Actor::Human) {
            Ok(view) => Ok(Some(view)),
            Err(error) if skipped(&error) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Append a board note where nothing waits on it: the work it describes goes on either
    /// way. A card that takes no note is skipped (see `add_board_history`); any other failure
    /// is logged rather than dropped.
    pub fn note_board_history(
        &self,
        project: &ProjectId,
        id: i64,
        english: &str,
        japanese: &str,
        now: DateTime<Utc>,
    ) {
        if let Err(error) = self.add_board_history(project, id, english, japanese, now) {
            eprintln!("board history on task #{id} of {project}: {error}");
        }
    }

    /// Append an AI work note using the same immutable/draft/archive guards as editing.
    pub fn add_history(
        &self,
        project: &ProjectId,
        id: i64,
        reason: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<TaskView, CliError> {
        self.append_history(project, id, reason, now, Actor::Ai)
    }

    fn append_history(
        &self,
        project: &ProjectId,
        id: i64,
        reason: Option<&str>,
        now: DateTime<Utc>,
        actor: Actor,
    ) -> Result<TaskView, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let mut task = reader::read_task_strict(shared, project, id)?;
        if task.archived_at.is_some() {
            return Err(CliError::TaskArchived { id });
        }
        crate::domain::ensure_ai_task_not_done(task.id, task.task_status, actor)?;
        if task.draft == Some(crate::domain::Draft::Human) {
            return Err(CliError::TaskIsDraft { id });
        }
        let language = self.history_language(project, &task)?;
        let fallback = format!(
            "Progress note in {}; {}.",
            task.task_status.label(),
            crate::business::store::ops::history_event::agent_clause(task.agent_status)
        );
        let japanese = format!(
            "{}での進捗を記録しました。エージェントは{}です。",
            task.task_status.label_ja(),
            task.agent_status.label_ja()
        );
        let reason = crate::business::store::ops::reason_or_default(
            reason,
            language.text(&fallback, &japanese).to_owned(),
        )?;
        let at = stamp(now);
        task.history.push(HistoryRecord {
            at,
            reason,
            by: crate::business::store::writer::by(),
        });
        task.updated_at = at;
        save_task(shared, &project_dir, &task)?;
        view(shared, project, id)
    }

    /// Put a task in a new place in its own lane: just before `before` in the
    /// order the board shows, or at the end of that order when `before` is
    /// `None` or is not in the lane. The lane is renumbered 1..n, and only the
    /// tasks whose position changed are rewritten. Reordering is not a work
    /// change, so it leaves `updatedAt` and the history alone.
    pub fn reorder_task(
        &self,
        project: &ProjectId,
        id: i64,
        before: Option<i64>,
    ) -> Result<Changed<TaskView>, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let task = reader::read_task_strict(shared, project, id)?;
        if task.archived_at.is_some() {
            return Err(CliError::TaskArchived { id });
        }
        let lane = task.task_status;
        let mut tasks: Vec<(i64, i64)> = Vec::new();
        for task_id in reader::task_ids(&project_dir)? {
            if let Ok(load) = reader::read_task_lenient(shared, project, task_id) {
                let task = load.view;
                if task.task_status == lane && task.archived_at.is_none() {
                    tasks.push((task.id, task.position));
                }
            }
        }
        // The board shows Done newest first, and the other lanes oldest first.
        tasks.sort_by_key(|&(task_id, position)| (position, task_id));
        let mut order: Vec<i64> = tasks.iter().map(|&(task_id, _)| task_id).collect();
        if lane == Column::Done {
            order.reverse();
        }
        order.retain(|&task_id| task_id != id);
        let at = before
            .and_then(|target| order.iter().position(|&task_id| task_id == target))
            .unwrap_or(order.len());
        order.insert(at, id);
        let count = order.len() as i64;
        let mut changed = false;
        for (index, &task_id) in order.iter().enumerate() {
            let index = index as i64;
            let position = if lane == Column::Done {
                count - index
            } else {
                index + 1
            };
            let current = tasks
                .iter()
                .find(|&&(other, _)| other == task_id)
                .map(|&(_, current)| current);
            if current == Some(position) {
                continue;
            }
            let mut task_file = reader::read_task_strict(shared, project, task_id)?;
            task_file.position = position;
            save_task(shared, &project_dir, &task_file)?;
            changed = true;
        }
        Ok(Changed {
            value: view(shared, project, id)?,
            changed,
        })
    }
}
