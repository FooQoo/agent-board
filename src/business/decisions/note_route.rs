//! Finding the question a request sent to a card answers.

use crate::business::decisions::record::{QuestionStatus, QuestionView};
use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::error::CliError;

impl FileStore {
    /// The open question of a card with the lowest number: the one a request sent to the card
    /// answers. A held question is not shown to the person, so it is never chosen. `None` when
    /// the card waits for no one.
    pub fn open_question_of_card(
        &self,
        project: &ProjectId,
        task_id: i64,
    ) -> Result<Option<QuestionView>, CliError> {
        Ok(self
            .snapshot(project)?
            .questions
            .into_iter()
            .filter(|q| q.status == QuestionStatus::Open && q.referenced_by.contains(&task_id))
            .min_by_key(QuestionView::number))
    }
}
