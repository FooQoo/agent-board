//! The rules of the operations on cards: moving, sending, reporting a run state, what an agent
//! may change, and whether the board runs a card.
//!
//! Each rule takes what a card says and answers with a refusal, or with what the caller still
//! has to check against the files (open questions, acceptance conditions, the agent's
//! connection). No rule reads or writes anything; the `business` operations and the entrances call them
//! under their own locks.

mod board_run;
mod done;
mod moves;
mod run_report;
mod send;

#[cfg(test)]
mod tests;

pub use board_run::is_board_managed;
pub use done::ensure_ai_task_not_done;
pub use moves::{
    MoveChecks, MoveMode, MovePlan, can_return_to_backlog, check_move_target, plan_move,
};
pub use run_report::{check_run_report, check_state_change, check_work_state};
pub use send::{check_send, check_sender};

use super::{Assignee, Column, Draft, RunState};
use crate::error::CliError;

/// What a rule reads of a card file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardSnapshot {
    pub id: i64,
    pub assignee: Assignee,
    pub status: Column,
    pub agent_status: RunState,
    pub draft: Option<Draft>,
    pub archived: bool,
    /// The card has recorded a result, so somebody has started it.
    pub has_results: bool,
}

/// The refusal of a move or state change on a draft: a person's own draft waits for its owner
/// to finalize it.
pub fn draft_refusal(id: i64, draft: Draft) -> CliError {
    match draft {
        Draft::Human => CliError::TaskIsDraft { id },
    }
}
