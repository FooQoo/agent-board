//! Whether the board runs a card now.

use crate::domain::RunFacts;

/// Whether the board runs this card now: the newest run of the card (`own`) or of its epic
/// (`epic`) is open, waiting to start or in a session. While it is, the card's run state is
/// derived from the run and no report changes it. A card whose runs have ended, or that never
/// had one, takes a report like any other card, and the report shows (see `derive_run_state`).
pub fn is_board_managed(own: Option<&RunFacts>, epic: Option<&RunFacts>) -> bool {
    [own, epic]
        .into_iter()
        .flatten()
        .any(|run| run.open || run.dispatched)
}
