//! The start of an epic's run on the board: the card the run takes up first moves to Doing, as
//! the card of a single run does. The cards after it stay in Todo until the session takes them
//! up; the run state of a card in Doing is derived from the epic's run (see
//! `crate::system::runs::state::run_of_card`), so nothing is written here but the lane.

use std::collections::HashMap;

use super::*;
use crate::business::store::model::{TaskView, ordered_waves};

impl FileStore {
    /// The board has just launched the session of epic `epic_id`'s run on `connection_id`: the
    /// card the run takes up first, the first AI card of the epic's order in Todo or Doing that is
    /// not a draft, moves to Doing as [`FileStore::mark_board_run_started`] moves a card's own. A
    /// run that has a card in Doing already goes on with it, and the cards after the first stay in
    /// Todo until the session takes them up. Returns the card that moved.
    pub fn mark_epic_run_started(
        &self,
        project: &ProjectId,
        epic_id: &str,
        connection_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<i64>, CliError> {
        let snapshot = self.board(project)?;
        let Some(epic) = snapshot.epics.iter().find(|e| e.id.as_str() == epic_id) else {
            return Ok(None);
        };
        let tasks: HashMap<i64, &TaskView> = snapshot.tasks.iter().map(|t| (t.id, t)).collect();
        let mut remaining = ordered_waves(epic, &snapshot.tasks)
            .into_iter()
            .flatten()
            .filter_map(|id| tasks.get(&id).copied())
            .filter(|task| {
                task.assignee == Assignee::Ai
                    && task.draft.is_none()
                    && matches!(task.task_status, Column::Todo | Column::Doing)
            });
        let Some(first) = remaining.next() else {
            return Ok(None);
        };
        if first.task_status == Column::Doing
            || remaining.any(|task| task.task_status == Column::Doing)
        {
            return Ok(None);
        }
        let moved = self.mark_board_run_started(project, first.id, connection_id, now)?;
        Ok(moved.then_some(first.id))
    }
}
