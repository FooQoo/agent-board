//! Delivering the notes of a card whose run is live: the pending notes are written to the
//! session's stdin as one user message, and the session takes them into the turn it is in.
//! The notes are also written into the run's log (`runs::log_notes`), whatever the provider.
//! When the run is not live (it started before the server did, or its input is closed) nothing
//! is written and the notes wait for the hook.

use crate::business::decisions::record::DeliveryWay;
use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::system::store::SessionPhase;

use crate::server::runs::log_notes::{self, LoggedNote};
use crate::server::runs::notes::pending_notes;

/// The work item of the card's active run when that run takes live messages.
pub(super) fn live_work(state: &AppState, project: &ProjectId, task_id: i64) -> Option<i64> {
    let session = state
        .runtime
        .store
        .board_run_session(project.as_str(), task_id, Some(SessionPhase::Execution))
        .ok()??;
    state
        .runtime
        .live
        .is_live(session.work_id)
        .then_some(session.work_id)
}

/// Write every pending note of the card to the live session and record them delivered.
pub(super) fn deliver(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
    work_id: i64,
) -> Result<(), String> {
    let notes = pending_notes(files, project, task_id);
    if notes.is_empty() {
        return Err("The notes were delivered already.".to_owned());
    }
    let texts: Vec<String> = notes.iter().map(|n| n.body.clone()).collect();
    state
        .runtime
        .live
        .send_user(
            work_id,
            &crate::server::runs::brief::live_brief(task_id, &texts),
        )
        .map_err(|e| e.to_string())?;
    crate::server::runs::notes::mark_delivered(files, project, &notes, DeliveryWay::Live);
    let logged: Vec<LoggedNote<'_>> = notes
        .iter()
        .map(|n| LoggedNote {
            text: &n.body,
            id: Some(&n.id),
        })
        .collect();
    log_notes::record(state, work_id, &logged, DeliveryWay::Live);
    Ok(())
}
