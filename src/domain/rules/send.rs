//! Sending a plan to Todo, the only way out of the Backlog.

use super::CardSnapshot;
use crate::domain::{Column, Draft};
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
