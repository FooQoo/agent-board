//! Letting go of a run that recorded nothing for too long, so that it can be resumed.

use std::time::Duration;

use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::system::cleanup::{Ended, RunEnd};
use crate::system::store::WorkId;

/// How long the stop waits for the worker to confirm that the process left.
const CONFIRM_WAIT: Duration = Duration::from_secs(10);

/// Stops the live process of the card's stalled run, through `RuntimeHost::end_run`. The stop is
/// recorded first, so its end is read as a stop and never retried by the scheduler; the card itself is left as it is, because
/// the recovery starts its next run at once. Returns whether the run no longer holds a slot.
pub(super) fn stop_stalled(state: &AppState, project: &ProjectId, task_id: i64) -> bool {
    let store = &state.runtime.store;
    let Ok(session) = store.board_run_session(project.as_str(), task_id, None) else {
        return false;
    };
    let Some(session) = session else {
        return true;
    };
    eprintln!(
        "run stop: card #{task_id} of project {} stopped by automatic stall handling",
        project.as_str()
    );
    // A run still starting answers `Starting`: it is looked at again at the next sweep.
    let files = FileStore::open(&state.shared);
    let ended = state.runtime.end_run_and_wait(
        &files,
        WorkId(session.work_id),
        RunEnd::Stopped,
        None::<fn()>,
        CONFIRM_WAIT,
    );
    match ended {
        Ok(Ended::Released) => true,
        Ok(_) => false,
        Err(error) => {
            eprintln!("run stop: stopping the stalled run of card #{task_id} failed: {error}");
            false
        }
    }
}
