//! Reporting a card's run state: a session through its connection, or a person on the screen.

use super::{CardSnapshot, draft_refusal, ensure_ai_task_not_done};
use crate::domain::{Actor, Assignee, Column, RunState};
use crate::error::CliError;

/// Which run states a task may take in a column. Only an AI task in Doing can be running or
/// paused; every other task is idle.
pub fn check_work_state(
    assignee: Assignee,
    column: Column,
    state: RunState,
) -> Result<(), CliError> {
    let allowed = state == RunState::Idle || (assignee == Assignee::Ai && column == Column::Doing);
    if allowed {
        Ok(())
    } else {
        Err(CliError::InvalidStateForAssignee)
    }
}

/// The only changes of the run state an agent or the web API may ask for, all in Doing:
/// idle to running, running to paused, and paused to running. Anything else is refused, so a
/// task that has run never goes back to idle. Asking for the state a task is in is no change.
pub fn check_state_change(from: RunState, to: RunState) -> Result<(), CliError> {
    if matches!(
        (from, to),
        (RunState::Idle, RunState::Running)
            | (RunState::Running, RunState::Paused)
            | (RunState::Paused, RunState::Running)
    ) {
        Ok(())
    } else {
        Err(CliError::InvalidStateChange {
            from: from.as_str(),
            to: to.as_str(),
        })
    }
}

/// The rules of a reported run state, in the order they refuse: an archived card, a Done card
/// an agent reports on, a draft, a Backlog card, a state the card cannot take, and a change that
/// is not allowed. An agent setting a card running that waits for answers is checked by the
/// caller, which reads the questions.
pub fn check_run_report(
    card: &CardSnapshot,
    state: RunState,
    actor: Actor,
) -> Result<(), CliError> {
    let id = card.id;
    if card.archived {
        return Err(CliError::TaskArchived { id });
    }
    ensure_ai_task_not_done(id, card.status, actor)?;
    if let Some(draft) = card.draft {
        return Err(draft_refusal(id, draft));
    }
    if card.status == Column::Backlog {
        return Err(CliError::TaskInBacklog { id });
    }
    check_work_state(card.assignee, card.status, state)?;
    if card.agent_status != state {
        check_state_change(card.agent_status, state)?;
    }
    Ok(())
}
