//! Moving a card between lanes.

use super::{CardSnapshot, draft_refusal, ensure_ai_task_not_done};
use crate::domain::{Actor, Column, Draft, RunState};
use crate::error::CliError;

/// Who moves: the CLI (drafts stay), the CLI with the open questions confirmed (`--force`), a
/// person in the Web UI, or that person after confirming the open questions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveMode {
    Agent,
    AgentConfirmed,
    User,
    UserConfirmed,
}

impl MoveMode {
    /// The command line never moves a draft.
    pub fn blocks_drafts(self) -> bool {
        matches!(self, Self::Agent | Self::AgentConfirmed)
    }

    /// The person confirmed the open questions of a card leaving the Backlog.
    pub fn confirmed(self) -> bool {
        matches!(self, Self::UserConfirmed | Self::AgentConfirmed)
    }
}

/// What a move does once the rules allow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovePlan {
    /// A Backlog card moved to Todo is sent: the send's own rules apply.
    Send { confirmed: bool },
    /// Any other move, with the checks the caller still makes against the files, in this order.
    Move(MoveChecks),
}

/// The checks of a move that need the files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MoveChecks {
    /// A person takes the card out of the Backlog past Todo: an open question about it is a
    /// warning the person confirms (`confirmed`).
    pub open_questions: bool,
    pub confirmed: bool,
    /// An agent finishes the card: its acceptance conditions are met and it waits for no answer.
    pub ai_done: bool,
    /// The card enters Todo or Doing, so an AI card needs a condition.
    pub ready_to_work: bool,
    /// The card enters Doing, so its agent, if it has one, must be live.
    pub agent_live: bool,
    /// The card leaves its lane; false when it is there already and nothing changes.
    pub changes_lane: bool,
}

/// The first checks of a move, before the session's right to write is checked: an archived
/// card, a card that left the lane the person saw (`from`), and a Done card an agent moves.
pub fn check_move_target(
    card: &CardSnapshot,
    from: Option<Column>,
    actor: Actor,
) -> Result<(), CliError> {
    if card.archived {
        return Err(CliError::TaskArchived { id: card.id });
    }
    if let Some(from) = from
        && card.status != from
    {
        return Err(CliError::TaskStatusChanged {
            id: card.id,
            current: card.status.as_str(),
        });
    }
    ensure_ai_task_not_done(card.id, card.status, actor)
}

/// Whether a person may take a card back to the Backlog: only a Todo card nobody has started (it
/// is Idle and has no results). The Summary sends the answer, so the screens offer the move only
/// where this allows it.
pub fn can_return_to_backlog(status: Column, agent_status: RunState, has_results: bool) -> bool {
    status == Column::Todo && agent_status == RunState::Idle && !has_results
}

/// The rules of moving `card` to `to`, after [`check_move_target`].
///
/// - Only a send leaves the Backlog: a move to Todo is the send. A person may take a card on to
///   Doing or Done, which follows the send's rules for open questions; an agent may not.
/// - Taking a card back to the Backlog is a person's decision, and only for a Todo card nobody
///   has started.
/// - An agent cannot move a card from Doing back to Todo.
pub fn plan_move(
    card: &CardSnapshot,
    to: Column,
    actor: Actor,
    mode: MoveMode,
) -> Result<MovePlan, CliError> {
    let id = card.id;
    if mode.blocks_drafts()
        && let Some(draft) = card.draft
    {
        return Err(draft_refusal(id, draft));
    }
    let mut checks = MoveChecks {
        confirmed: mode.confirmed(),
        ..MoveChecks::default()
    };
    if card.status == Column::Backlog && to != Column::Backlog {
        if to == Column::Todo {
            return Ok(MovePlan::Send {
                confirmed: mode.confirmed(),
            });
        }
        if actor != Actor::Human {
            return Err(CliError::TaskInBacklog { id });
        }
        if card.draft == Some(Draft::Human) {
            return Err(CliError::TaskIsDraft { id });
        }
        checks.open_questions = true;
    }
    if to == Column::Backlog && card.status != Column::Backlog {
        if actor == Actor::Ai {
            return Err(CliError::HumanOnly {
                action: "moving a card back to the Backlog".into(),
            });
        }
        if !can_return_to_backlog(card.status, card.agent_status, card.has_results) {
            return Err(CliError::InvalidValue {
                field: "to".into(),
                reason: "Only a Todo card that has not been started can go back to the Backlog."
                    .into(),
            });
        }
    }
    checks.ai_done = actor == Actor::Ai && to == Column::Done && card.status != Column::Done;
    if actor == Actor::Ai && card.status == Column::Doing && to == Column::Todo {
        return Err(CliError::HumanOnly {
            action: "moving a task from Doing back to Todo".into(),
        });
    }
    checks.changes_lane = card.status != to;
    checks.ready_to_work = matches!(to, Column::Todo | Column::Doing) && checks.changes_lane;
    checks.agent_live = to == Column::Doing && checks.changes_lane;
    Ok(MovePlan::Move(checks))
}
