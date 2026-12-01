//! The short note a resumed run starts with, so that it does not stop at the same place again.

use crate::domain::ProjectId;
use crate::file_store::model::TaskView;
use crate::server::AppState;

/// Why a run recovers an earlier one without a person asking for it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum Recovery {
    /// The same agent resumes the saved session.
    Retry,
}

/// What a resumed run is told about why the earlier one stopped, and the card's history line
/// that says the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResumeNote {
    /// The text put before the first message of the run.
    pub agent: String,
    /// The line added to the card's history, in English and in Japanese.
    pub english: String,
    pub japanese: String,
}

/// The note for the run about to start for `task`, from the state the last sweep derived.
pub(crate) fn note_for(
    _state: &AppState,
    _project: &ProjectId,
    _task: &TaskView,
    _recovery: Option<&Recovery>,
) -> Option<ResumeNote> {
    None
}
