//! A Done card is closed to agents.

use crate::domain::{Actor, Column};
use crate::error::CliError;

/// A Done task is immutable to an agent. A person keeps the paths that reopen or edit it.
pub fn ensure_ai_task_not_done(id: i64, status: Column, actor: Actor) -> Result<(), CliError> {
    if actor == Actor::Ai && status == Column::Done {
        Err(CliError::TaskIsDone { id })
    } else {
        Ok(())
    }
}
