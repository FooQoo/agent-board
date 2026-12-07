use std::path::Path;

use super::record::Question;
use crate::business::store::FileStore;
use crate::business::store::history::{ParseMode, parse_task};
use crate::business::store::reader;
use crate::domain::ProjectId;
use crate::error::CliError;

impl FileStore {
    /// Check every current task reference before accepting an answer. The project lock keeps
    /// these references and their assignments stable until the receipt is saved.
    pub(super) fn ensure_answer_session_may_write(
        &self,
        project: &ProjectId,
        project_dir: &Path,
        question: &Question,
    ) -> Result<(), CliError> {
        let shared = self.shared_dir();
        let mut tasks = Vec::new();
        // The question's task list is authoritative for ordinary links. Check it first and
        // fail closed if one of those task files is malformed.
        for id in &question.tasks {
            let task = reader::read_task_strict(shared, project, *id)?;
            crate::business::store::ops::assignment::check_session_write_without_touch(
                shared,
                project_dir,
                None,
                &task,
            )?;
            tasks.push(task);
        }
        for id in reader::task_ids(project_dir)? {
            if question.tasks.contains(&id) {
                continue;
            }
            // A broken unrelated task must not prevent an answer from being taken in. A
            // readable task that names this question still gets the full authority check.
            let Ok(task) = reader::read_task_strict(shared, project, id) else {
                continue;
            };
            let Ok(text) = reader::read_body(shared, project, id) else {
                continue;
            };
            let parsed = parse_task(&text, ParseMode::Stored);
            if parsed.questions.iter().any(|q| q == &question.id) {
                crate::business::store::ops::assignment::check_session_write_without_touch(
                    shared,
                    project_dir,
                    None,
                    &task,
                )?;
                tasks.push(task);
            }
        }
        // Do not refresh the connection until every linked task passed authorization.
        for task in &tasks {
            crate::business::store::ops::assignment::ensure_session_may_write(
                shared,
                project_dir,
                task,
            )?;
        }
        Ok(())
    }

    /// A note to a card (`target`) is the card's to take in, as with `message ack`: every
    /// session but the card's agent is refused before anything is written. A note whose card
    /// was deleted has no agent left to keep it for.
    pub(super) fn ensure_note_session_may_write(
        &self,
        project: &ProjectId,
        project_dir: &Path,
        target: Option<i64>,
    ) -> Result<(), CliError> {
        let Some(target) = target else {
            return Ok(());
        };
        let shared = self.shared_dir();
        match reader::read_task_strict(shared, project, target) {
            Ok(task) => crate::business::store::ops::assignment::ensure_session_may_write(
                shared,
                project_dir,
                &task,
            ),
            Err(CliError::TaskNotFound { .. }) => Ok(()),
            Err(error) => Err(error),
        }
    }
}
