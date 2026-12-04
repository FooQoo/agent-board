//! Letting go of a run that recorded nothing for too long, so that it can be resumed.

use std::time::{Duration, Instant};

use crate::domain::ProjectId;
use crate::runtime::WorkId;
use crate::runtime::scheduler::process::STOP_GRACE;
use crate::runtime::scheduler::stop_run;
use crate::server::AppState;

/// How long the stop waits for the worker to confirm that the process left.
const CONFIRM_WAIT: Duration = Duration::from_secs(10);

/// Stops the live process of the card's stalled run. The stop is recorded first, so its end is
/// read as a stop and never retried by the scheduler; the card itself is left as it is, because
/// the recovery starts its next run at once. Returns whether the run no longer holds a slot.
pub(super) fn stop_stalled(state: &AppState, project: &ProjectId, task_id: i64) -> bool {
    let store = &state.runtime.store;
    let Ok(session) = store.board_run_session(project.as_str(), task_id, None) else {
        return false;
    };
    let Some(session) = session else {
        return true;
    };
    let (Some(pid), Some(fingerprint)) = (session.pid, session.fingerprint.clone()) else {
        // Still starting: it is looked at again at the next sweep.
        return false;
    };
    let work = WorkId(session.work_id);
    eprintln!(
        "run stop: card #{task_id} of project {} stopped by automatic stall handling",
        project.as_str()
    );
    let _ = store.request_board_run_stop(work, chrono::Utc::now().timestamp());
    if !stop_run(&state.runtime.live, work.0, pid, &fingerprint, STOP_GRACE) {
        return false;
    }
    state.runtime.notify("run_stopped", Some(work), None);
    let deadline = Instant::now() + CONFIRM_WAIT;
    while Instant::now() < deadline {
        match store.board_run_state(project.as_str(), task_id) {
            Ok(run) if run.state == "running" => std::thread::sleep(Duration::from_millis(100)),
            _ => return true,
        }
    }
    false
}
