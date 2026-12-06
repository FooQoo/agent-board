//! What a board-launched session reads from and writes to the card it was started from, apart
//! from its connection (see `system::resources::connection`).

use std::path::Path;

use super::Claim;
use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::system::{runs::BoardRunLink, runs::is_run_key, store::RuntimeStore};

/// Notes on, and the progress of, the card a board run was started from.
pub struct CardNotes {
    files: FileStore,
    store: RuntimeStore,
}

impl CardNotes {
    pub fn new(shared: &Path, store: RuntimeStore) -> Self {
        Self {
            files: FileStore::open(shared),
            store,
        }
    }

    /// Add a note to the history of the card this claim was started from, in the card's
    /// language. A work item without a card, or a card that takes no note, is left as it is.
    pub fn note_on_card(&self, claim: &Claim, english: &str, japanese: &str) {
        let Ok(Some(BoardRunLink::Task {
            project_id,
            task_id,
        })) = self.store.board_run_link_of(claim.work_id)
        else {
            return;
        };
        if is_run_key(task_id) {
            return;
        }
        let Ok(project) = project_id.parse::<ProjectId>() else {
            return;
        };
        let _ = self.files.add_localized_history(
            &project,
            task_id,
            english,
            japanese,
            crate::clock::now(),
        );
    }

    /// How many history entries and results the card this claim was started from has: it grows
    /// when the run records progress. `None` for a work item without a card.
    pub fn card_records(&self, claim: &Claim) -> Option<usize> {
        let Ok(Some(BoardRunLink::Task {
            project_id,
            task_id,
        })) = self.store.board_run_link_of(claim.work_id)
        else {
            return None;
        };
        let project = project_id.parse::<ProjectId>().ok()?;
        if is_run_key(task_id) {
            // An epic's run records on its cards: the sum of theirs grows with its progress.
            let epic = self.store.epic_of_run_key(&project_id, task_id).ok()??;
            let board = crate::system::runs::state::view::board(&self.files, &project).ok()?;
            return Some(
                board
                    .tasks
                    .iter()
                    .filter(|task| task.epic_id.as_deref() == Some(epic.as_str()))
                    .map(|task| task.history.len() + task.results.len())
                    .sum(),
            );
        }
        let task = crate::system::runs::state::view::task(&self.files, &project, task_id).ok()?;
        Some(task.history.len() + task.results.len())
    }
}
