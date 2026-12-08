//! The rule that a planned epic's cards run in the epic's run: a new start of one card alone is
//! refused unless a person explicitly asked for it (`--force`), and a run that continues a forced
//! run of the card is not new. Every start of a card's own run is held to it: "Run now" and the
//! run log on the board page, the run route, a note, an answer, and the automatic recovery.

use super::{Alone, Refusal, StartError, refused};
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::system::store::RuntimeError;

/// How a card stands toward running on its own, outside its epic's run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Standing {
    /// The card is outside a planned epic: it runs on its own as any card does.
    Free,
    /// The card belongs to a planned epic, and its latest run was started alone by a person's
    /// explicit instruction (or continues such a run) with no run of the epic since: its next
    /// run continues the exception.
    Continues,
    /// The card belongs to this planned epic, whose run does its cards.
    EpicRun(String),
}

/// The planned epic of a card, whose run does its cards: any epic but the open-ended `BUG` and
/// `ENHANCEMENT`, which only sort cards. `None` for a card outside an epic.
fn planned_epic(epic: Option<&str>) -> Option<&str> {
    epic.filter(|epic| !crate::domain::is_open_ended_epic(epic))
}

/// How the card `task_id` of `epic` stands toward running on its own.
pub(crate) fn standing(
    state: &AppState,
    project: &ProjectId,
    task_id: i64,
    epic: Option<&str>,
) -> Result<Standing, RuntimeError> {
    let Some(epic) = planned_epic(epic) else {
        return Ok(Standing::Free);
    };
    let continues = state
        .runtime
        .store
        .card_run_forced(project.as_str(), task_id, Some(epic))?;
    Ok(if continues {
        Standing::Continues
    } else {
        Standing::EpicRun(epic.to_owned())
    })
}

/// Applies the rule that a planned epic's card runs in its epic's run, as `alone` says. A new
/// start alone of such a card is refused unless a person explicitly asked for it; a run that
/// continues a forced run of the card is not new (`register_card_run` carries the mark on to
/// it). Returns whether this start is a forced one, to be marked on its run.
pub(super) fn forced_alone(
    state: &AppState,
    project: &ProjectId,
    task: &crate::business::store::model::TaskView,
    alone: Alone,
) -> Result<bool, StartError> {
    let standing =
        standing(state, project, task.id, task.epic_id.as_deref()).map_err(StartError::Runtime)?;
    match (standing, alone) {
        (Standing::Free, _) => Ok(false),
        (_, Alone::Forced) => Ok(true),
        (Standing::Continues, Alone::Checked) => Ok(false),
        (Standing::EpicRun(epic), Alone::Checked) => Err(refused(
            Refusal::EpicRun(epic.clone()),
            format!(
                "Card #{} belongs to the epic {epic}, whose cards run together in the epic's run. Start the epic's run with orchestrate run-epic {epic}, or on the board. Run the card alone with --force only when the user explicitly asks for this card to run alone.",
                task.id
            ),
        )),
    }
}
