//! How a card's run starts, and what makes room for it: a run that only waits to start gives
//! way when a person or the board hands the card to another agent.

use super::Order;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::server::runs::blockers::duplicate_run_blocker;
use crate::system::store::WorkId;

/// How a card's run starts: whether it may wait for a free slot, whether it keeps the order of
/// the card's epic, which agent runs it, and what recovery says about it.
#[derive(Clone, Copy)]
pub(crate) struct StartOptions<'a> {
    pub queue_when_busy: bool,
    pub order: Order,
    /// The agent a person chose for this run; the card's own agent without one.
    pub agent: Option<&'a str>,
    /// Why the run recovers an earlier one, so that its first message and the card's history
    /// say so.
    pub recovery: Option<&'a crate::server::runs::resume_note::Recovery>,
    /// Whether the start is held to the rule that a planned epic's card runs in its epic's run.
    pub alone: Alone,
}

/// How a start treats a card of a planned epic (any epic but the open-ended `BUG` and
/// `ENHANCEMENT`), whose cards run together in the epic's run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Alone {
    /// The start is not held to the rule.
    Unchecked,
    /// A new start of the card alone is refused (`epic_run_required`); a run that continues a
    /// forced run of the card is not new and starts.
    Checked,
    /// A person explicitly asked to run the card alone (`orchestrate run --force`). The run is
    /// marked forced, so its resumes and recoveries continue it.
    Forced,
}

impl StartOptions<'static> {
    pub(crate) const DEFAULT: StartOptions<'static> = StartOptions {
        queue_when_busy: false,
        order: Order::Keep,
        agent: None,
        recovery: None,
        alone: Alone::Unchecked,
    };
}

impl StartOptions<'_> {
    /// Another agent takes the card over (a person chose it, or the board recovers the run), so a
    /// run that only waits to start does not keep it from starting.
    pub(crate) fn takes_over(&self) -> bool {
        self.agent.is_some() || self.recovery.is_some()
    }
}

/// Why a run cannot start because the card has one already. A run that only waits to start
/// does not count when `takeover` says another agent takes the card over.
pub(super) fn start_blocker(
    state: &AppState,
    project: &ProjectId,
    task_id: i64,
    takeover: bool,
) -> Option<String> {
    if let Some(reason) = epic_run_blocker(state, project, task_id) {
        return Some(reason);
    }
    let waiting = takeover
        && state
            .runtime
            .store
            .board_run_state(project.as_str(), task_id)
            .is_ok_and(|run| run.state == "queued");
    if waiting {
        return None;
    }
    duplicate_run_blocker(state, project, task_id)
}

/// Why a card cannot run on its own: its epic has a run that is queued or going, and that run
/// does the card.
fn epic_run_blocker(state: &AppState, project: &ProjectId, task_id: i64) -> Option<String> {
    let files = crate::business::store::FileStore::open(&state.shared);
    let epic = crate::system::runs::state::view::task(&files, project, task_id)
        .ok()?
        .epic_id?;
    let row = state
        .runtime
        .store
        .epic_run(project.as_str(), &epic)
        .ok()??;
    let run = state
        .runtime
        .store
        .board_run_state_of(
            project.as_str(),
            &crate::system::runs::RunOwner::Epic(row.run_key),
        )
        .ok()?;
    matches!(run.state, "queued" | "running")
        .then(|| format!("This card's epic {epic} is running; its run does this card."))
}

/// The work item of the card's run that only waits to start, if it has one.
pub(crate) fn waiting_work(state: &AppState, project: &ProjectId, task_id: i64) -> Option<i64> {
    let run = state
        .runtime
        .store
        .board_run_state(project.as_str(), task_id)
        .ok()?;
    run.work_id.filter(|_| run.state == "queued")
}

/// Gives up the run of the card that waits to start, so another run takes its place.
pub(crate) fn release_waiting_run(state: &AppState, project: &ProjectId, task_id: i64) {
    let Ok(run) = state
        .runtime
        .store
        .board_run_state(project.as_str(), task_id)
    else {
        return;
    };
    if let (true, Some(work)) = (run.state == "queued", run.work_id) {
        let files = crate::business::store::FileStore::open(&state.shared);
        let replaced = crate::system::cleanup::RunEnd::Replaced;
        if let Err(error) = state.runtime.end_run(&files, WorkId(work), replaced) {
            eprintln!("run start: giving up the waiting run of card #{task_id} failed: {error}");
        }
    }
}
