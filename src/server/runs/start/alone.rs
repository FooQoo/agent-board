//! The rule that a planned epic's cards run in the epic's run: a new start of one card alone is
//! refused unless a person explicitly asked for it (`--force`), and a run that continues a forced
//! run of the card is not new.

use super::{Alone, Refusal, StartError, refused};
use crate::domain::ProjectId;
use crate::server::AppState;

/// The planned epic of a card, whose run does its cards: any epic but the open-ended `BUG` and
/// `ENHANCEMENT`, which only sort cards. `None` for a card outside an epic.
fn planned_epic(task: &crate::business::store::model::TaskView) -> Option<&str> {
    task.epic_id
        .as_deref()
        .filter(|epic| !crate::domain::is_open_ended_epic(epic))
}

/// Applies the rule that a planned epic's card runs in its epic's run, as `alone` says. A new
/// start alone of such a card is refused unless a person explicitly asked for it; a run that
/// continues a forced run of the card is not new. Returns whether this start is a forced one, to
/// be marked on its run.
pub(super) fn forced_alone(
    state: &AppState,
    project: &ProjectId,
    task: &crate::business::store::model::TaskView,
    alone: Alone,
) -> Result<bool, StartError> {
    let Some(epic) = planned_epic(task) else {
        return Ok(false);
    };
    match alone {
        Alone::Unchecked => Ok(false),
        Alone::Forced => Ok(true),
        Alone::Checked => {
            let continues = state
                .runtime
                .store
                .card_run_forced(project.as_str(), task.id)
                .map_err(StartError::Runtime)?;
            if continues {
                return Ok(false);
            }
            Err(refused(
                Refusal::EpicRun(epic.to_owned()),
                format!(
                    "Card #{} belongs to the epic {epic}, whose cards run together in the epic's run. Start the epic's run on the board. Run the card alone with --force only when the user explicitly asks for this card to run alone.",
                    task.id
                ),
            ))
        }
    }
}
