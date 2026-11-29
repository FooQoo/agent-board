//! Delivering the notes of a card whose run is live: the pending notes are written to the
//! session's stdin as one user message, and the session takes them into the turn it is in.
//! When the run is not live (it is Codex, started before the server did, or its input is
//! closed) nothing is written and the notes wait for the hook.

use crate::domain::ProjectId;
use crate::file_store::FileStore;
use crate::file_store::qa::DeliveryWay;
use crate::rap::SessionPhase;
use crate::server::AppState;

use super::brief::pending_notes;

/// The work item of the card's active run when that run takes live messages.
pub(super) fn live_work(state: &AppState, project: &ProjectId, task_id: i64) -> Option<i64> {
    let session = state
        .rap
        .store
        .board_run_session(project.as_str(), task_id, Some(SessionPhase::Execution))
        .ok()??;
    state
        .rap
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
        .rap
        .live
        .send_user(
            work_id,
            &crate::server::api::run_brief::live_brief(task_id, &texts),
        )
        .map_err(|e| e.to_string())?;
    for note in &notes {
        let _ =
            files.mark_note_delivered(project, &note.id, DeliveryWay::Live, crate::clock::now());
    }
    Ok(())
}
