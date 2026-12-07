//! Whether the board runs a card and shows it Running now, for the decisions that leave such a
//! card alone: a change of its agent and the deletion of its agent.
//!
//! A card the board runs never stores Running; its state is derived from the run. So these
//! decisions read the state the board shows (`TaskView::effective_state`), and a card the board
//! does not run keeps its stored state, which the caller checks as before.

use std::path::Path;

use crate::business::store::model::TaskView;
use crate::business::store::reader;
use crate::domain::{ProjectId, RunState};

/// Puts the run state the board derives from its runs on views of one project's cards:
/// `crate::system::runs::state::overlay_tasks`. The store never opens the board's database, so
/// the caller passes it in, and the store calls it under the project lock.
pub type PutRunState<'a> = &'a dyn Fn(&Path, &ProjectId, &mut [TaskView]);

/// The cards among `ids` that the board runs and shows Running now, read under the project lock.
/// A card that cannot be read is left out, as the callers leave such a card out of the change.
pub(super) fn running_on_board(
    shared: &Path,
    project: &ProjectId,
    ids: impl IntoIterator<Item = i64>,
    put_run_state: PutRunState<'_>,
) -> Vec<i64> {
    let mut views: Vec<TaskView> = ids
        .into_iter()
        .filter_map(|id| reader::read_task_locked(shared, project, id).ok())
        .collect();
    put_run_state(shared, project, &mut views);
    views
        .iter()
        .filter(|view| view.runs_on_board() && view.effective_state() == RunState::Running)
        .map(|view| view.id)
        .collect()
}
