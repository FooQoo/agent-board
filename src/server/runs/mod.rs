//! The run operations: starting, stopping, and resuming the run of a card or an epic, whatever
//! asks for it. The board page and an orchestrator chat (`agboard orchestrate`) reach them
//! through the same routes, and the board itself through recovery, a request's implementation,
//! a note to a stopped card, and a change of agent. A route in `server::api` only reads the
//! request, calls one of these, and writes the answer.
//!
//! - [`start`]: a card's run (`start_card_run_with`), with the checks every start shares.
//! - [`epic_start`]: an epic's run, one session for the cards it still has to do.
//! - [`note_resume`]: a note to a card that is not running starts its next run.
//! - [`stop`]: the stop of a card's run, and of the run of an epic or a request.
//! - [`session`]: which session the run uses, and the one enqueue every start ends in.
//! - [`agent`], [`blockers`], [`workspace`]: the agent, the checks, and the folder of a run.
//! - [`brief`], [`notes`], [`publish`], [`resume_note`]: what the first message says.

pub(crate) mod agent;
pub(crate) mod blockers;
pub(crate) mod brief;
pub(crate) mod enqueue;
pub(crate) mod epic_start;
pub(crate) mod log_notes;
pub(crate) mod note_resume;
pub(crate) mod notes;
pub(crate) mod publish;
pub(crate) mod resume_note;
pub(crate) mod session;
pub(crate) mod start;
pub(crate) mod stop;
pub(crate) mod workspace;

use std::sync::Mutex;

/// Serializes the checks and the enqueue of every run start: a card's, an epic's, a note's
/// delivery, and a request's plan. The checks of one start see the runs that every other start
/// queued, so two starts never both pass for the same card or the same workspace.
pub(crate) static RUN_START_LOCK: Mutex<()> = Mutex::new(());

/// The time now in Unix seconds, as the run database keeps it.
pub(crate) fn now_secs() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}
