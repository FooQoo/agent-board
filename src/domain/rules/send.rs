//! Sending a plan to Todo, the only way out of the Backlog.

use super::CardSnapshot;
use crate::domain::{Actor, Column, Draft};
use crate::error::CliError;

/// Whether a card can be sent: an archived card or a person's draft is refused. `Ok(false)` is
/// a card that is already out of the Backlog, so a retry changes nothing.
pub fn check_send(card: &CardSnapshot) -> Result<bool, CliError> {
    if card.archived {
        return Err(CliError::TaskArchived { id: card.id });
    }
    if card.draft == Some(Draft::Human) {
        return Err(CliError::TaskIsDraft { id: card.id });
    }
    Ok(card.status == Column::Backlog)
}

/// A person or an agent (on the user's instruction) sends a plan. An open question is a warning
/// only a person confirms with `ack`; the question stays, so no agent can run the card until it
/// is answered. `open` is the numbers of the open questions about the cards sent.
pub fn check_sender(actor: Actor, ack: bool, open: Vec<String>) -> Result<(), CliError> {
    if ack && actor == Actor::Ai {
        return Err(CliError::HumanOnly {
            action: "confirming a send with open questions".into(),
        });
    }
    if !open.is_empty() && !ack {
        return Err(CliError::SendWithOpenQuestions { ids: open });
    }
    Ok(())
}
