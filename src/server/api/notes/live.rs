//! Delivering the notes of a card whose run is live: the pending notes are written to the
//! session's stdin as one user message, and the session takes them into the turn it is in.
//! When the run is not live (it is Codex, started before the server did, or its input is
//! closed) nothing is written and the notes wait for the hook.

use crate::business::decisions::record::DeliveryWay;
use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::system::execution::output_path;
use crate::system::run_log::record_note;
use crate::system::{store::SessionPhase, store::WorkId};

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
    for note in &notes {
        let _ =
            files.mark_note_delivered(project, &note.id, DeliveryWay::Live, crate::clock::now());
    }
    let ids: Vec<&str> = notes.iter().map(|n| n.id.as_str()).collect();
    record_in_log(state, work_id, &texts, &ids);
    Ok(())
}

/// Writes the delivered notes beside the run's output so the run log shows them, once each: the
/// notes are written here, at the one place a note is delivered. A failure only leaves the log
/// without the note; the delivery stands.
fn record_in_log(state: &AppState, work_id: i64, texts: &[String], ids: &[&str]) {
    let Ok(Some(run)) = state.runtime.store.run_log_state(WorkId(work_id)) else {
        return;
    };
    let Some(attempt) = run.attempts.last() else {
        return;
    };
    let dir = crate::system::mode::data_dir_of(&state.shared).join(crate::id_name!("-logs"));
    let output = output_path(&dir, attempt.attempt_id);
    let ts = crate::clock::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    for (text, id) in texts.iter().zip(ids) {
        let _ = record_note(&dir, attempt.attempt_id, &output, &ts, text, Some(id));
    }
}
