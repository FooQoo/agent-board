//! Writing the notes a person sent to a run into the log of that run, so the run log shows each
//! one where it reached the agent, whatever the provider. Every way a person's note reaches a
//! session the board started goes through here: typed into a live session (a card's, a plan's,
//! or an epic's), or handed to the run it starts (a resumed session, or a new one).
//!
//! A note is written beside the output of an attempt (`run_log::record_note`), after the output
//! that attempt has so far. A live note sits where it arrived. A note that starts the next run is
//! written into the run before it, so it shows at its end, just above where the next run begins:
//! the new run has no attempt yet when the note is handed over.

use crate::business::decisions::record::DeliveryWay;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::system::execution::output_path;
use crate::system::run_log::{NoteEntry, record_note};
use crate::system::runs::RunOwner;
use crate::system::store::WorkId;

/// A note as the log shows it: its text and, for a card's note, its id in the card's note list.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LoggedNote<'a> {
    pub text: &'a str,
    pub id: Option<&'a str>,
}

/// Writes `notes` into the log of `work_id`, after the output of its newest attempt so far. A
/// work item that never started an attempt has no log to write to. A failure only leaves the
/// log without the note; the delivery stands.
pub(crate) fn record(state: &AppState, work_id: i64, notes: &[LoggedNote<'_>], way: DeliveryWay) {
    if notes.is_empty() {
        return;
    }
    let Ok(Some(run)) = state.runtime.store.run_log_state(WorkId(work_id)) else {
        return;
    };
    let Some(attempt) = run.attempts.last() else {
        return;
    };
    let dir = crate::system::mode::data_dir_of(&state.shared).join(crate::id_name!("-logs"));
    let output = output_path(&dir, attempt.attempt_id);
    let ts = crate::clock::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    for note in notes {
        let entry = NoteEntry {
            ts: &ts,
            text: note.text,
            note_id: note.id,
            way,
        };
        let _ = record_note(&dir, attempt.attempt_id, &output, &entry);
    }
}

/// The newest run of `owner`, read before a note starts the next one: the run whose log the
/// note is written into. `None` when the owner has never run.
pub(crate) fn latest_work(state: &AppState, project: &ProjectId, owner: &RunOwner) -> Option<i64> {
    state
        .runtime
        .store
        .board_run_state_of(project.as_str(), owner)
        .ok()?
        .work_id
}
