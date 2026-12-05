//! Which run state a card shows: the derived one or the one in its file.

use chrono::{DateTime, Utc};

use super::RunState;
use super::run_state::{RunStateInfo, StateSource};

impl RunStateInfo {
    /// Whether the derived state replaces the one in the card file: it does for a card the board
    /// runs; a card it does not run (a person's card, a manual or outside session) keeps its
    /// stored state.
    pub fn replaces_stored(&self) -> bool {
        self.source == StateSource::Scheduler
    }
}

/// The state a card shows, from its derived state and the one in its file: the one rule every
/// reader applies, so the board, a card's detail, `agboard ls`, the hook, and the progress table
/// show the same state.
pub fn shown_state(info: Option<&RunStateInfo>, stored: RunState) -> RunState {
    info.filter(|info| info.replaces_stored())
        .map_or(stored, |info| info.state)
}

/// When the shown state began, when it is the derived one and the scheduler knows; `None` leaves
/// the time in the card file.
pub fn shown_since(info: Option<&RunStateInfo>) -> Option<DateTime<Utc>> {
    info.filter(|info| info.replaces_stored())
        .and_then(|info| info.since)
}
