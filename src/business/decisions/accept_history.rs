//! The history line of a card whose run the board resumed with answers.

use chrono::{DateTime, Utc};

use super::accept::{is_resume_entry_for, resume_texts};
use crate::business::store::FileStore;
use crate::business::store::reader;
use crate::domain::ProjectId;

impl FileStore {
    /// Says in the history of card `task_id` that it resumed after `answers` (each a question ID
    /// and when it was answered), once per answer. The board resumes the run itself, so no
    /// agent connection exists yet to write the line when the answers are accepted
    /// (`accept_answers`); an answer whose line is there already, whoever wrote it, is not
    /// written again.
    pub fn note_resumed_after_answers(
        &self,
        project: &ProjectId,
        task_id: i64,
        answers: &[(String, DateTime<Utc>)],
        now: DateTime<Utc>,
    ) {
        let Ok(task) = reader::read_task_strict(self.shared_dir(), project, task_id) else {
            return;
        };
        let missing: Vec<&str> = answers
            .iter()
            .filter(|(id, at)| {
                !task
                    .history
                    .iter()
                    .any(|entry| entry.at >= *at && is_resume_entry_for(&entry.reason, id))
            })
            .map(|(id, _)| id.as_str())
            .collect();
        if missing.is_empty() {
            return;
        }
        let (english, japanese) = resume_texts(&missing.join(", "));
        self.note_board_history(project, task_id, &english, &japanese, now);
    }
}
