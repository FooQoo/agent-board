//! The connection a session the board launches works under.
//!
//! The board allocates it just before it launches the session, so the session can update its
//! own card with `agboard`, and releases it when the attempt ends. The secret exists only in
//! the value handed to the launcher; the board keeps its digest. The record carries the attempt
//! it was opened for, so the release finds it from the stored records alone, also after a
//! restart of the server.

use std::path::Path;

use crate::business::store::{FileStore, RunScope};
use crate::domain::ProjectId;
use crate::system::scheduler::Claim;
use crate::system::scheduler::runner::AdapterError;
use crate::system::{runs::BoardRunLink, runs::is_run_key, store::RuntimeStore};

/// Allocates and releases the connections of board-launched sessions, one per attempt.
pub struct RunConnections {
    files: FileStore,
    store: RuntimeStore,
}

impl RunConnections {
    pub fn new(shared: &Path, store: RuntimeStore) -> Self {
        Self {
            files: FileStore::open(shared),
            store,
        }
    }

    /// Allocate the connection for the agent of the board run this claim was started from, and
    /// put its card in Doing and running on it. Returns the connection's secret. A work item
    /// that was not started from the board, or that has no agent, gets none; the planning run
    /// of a request changes no card.
    pub fn allocate(&self, claim: &Claim) -> Result<Option<String>, AdapterError> {
        let failed = |e: &dyn std::fmt::Display| AdapterError::Failed(e.to_string());
        let Some(link) = self
            .store
            .board_run_link_of(claim.work_id)
            .map_err(|e| failed(&e))?
        else {
            return Ok(None);
        };
        // The agent the attempt was reserved for: the card's agent when the run started, or the
        // one kept for a run without a card.
        let configured = self
            .store
            .attempt_agent(claim.attempt_id)
            .map_err(|e| failed(&e))?;
        let (project, agent_id, card, request_id) = match link {
            // The run of a card, or of an epic (a negative key): it works as the agent the
            // board configured for it, and the cards an epic's run does are the agent's to move.
            BoardRunLink::Task {
                project_id,
                task_id,
            } => {
                let project = project_id.parse::<ProjectId>().map_err(|e| failed(&e))?;
                let Some(agent_id) = configured else {
                    return Ok(None);
                };
                (project, agent_id, Some(task_id), None)
            }
            // The planning run of a request has no card: it works as the first agent with the
            // planning role.
            BoardRunLink::Request {
                project_id,
                request_id,
            } => {
                let project = project_id.parse::<ProjectId>().map_err(|e| failed(&e))?;
                let agent_id = match configured {
                    Some(agent_id) => agent_id,
                    None => match self.files.planning_agent(&project) {
                        Ok(crate::business::store::PlanningAgent::Ready { agent_id, .. }) => {
                            agent_id
                        }
                        Ok(crate::business::store::PlanningAgent::NoTool { .. })
                        | Err(crate::error::CliError::NoAgentForRole { .. }) => return Ok(None),
                        Err(e) => return Err(failed(&e)),
                    },
                };
                (project, agent_id, None, Some(request_id))
            }
        };
        // Each run has its own connection: a run of another card of the same agent keeps its
        // own, and only a new run of this card replaces the earlier one.
        let run = match card {
            // An epic's run is tied to the epic, so the session sees the cards of that epic.
            Some(key) if is_run_key(key) => match self.store.epic_of_run_key(project.as_str(), key)
            {
                Ok(Some(epic_id)) => RunScope::Epic { epic_id },
                _ => RunScope::Card { task_id: key },
            },
            Some(task_id) => RunScope::Card { task_id },
            None => RunScope::Request {
                request_id: request_id.unwrap_or_default(),
            },
        };
        let connected = self
            .files
            .open_board_run_connection(
                &project,
                &agent_id,
                provider_tool(claim),
                "board run",
                run,
                Some(claim.attempt_id.0),
                crate::clock::now(),
            )
            .map_err(|e| failed(&e))?;
        // The card of a task run is in Doing and running from the moment its process starts. A
        // card that cannot take that change keeps its state, and the run goes on anyway. An
        // epic's run takes up its first card the same way; the session moves each later card to
        // Doing when it takes that card up.
        match card {
            Some(key) if is_run_key(key) => {
                if let Ok(Some(epic)) = self.store.epic_of_run_key(project.as_str(), key) {
                    let _ = self.files.mark_epic_run_started(
                        &project,
                        &epic,
                        &connected.connection.id,
                        crate::clock::now(),
                    );
                }
            }
            Some(task_id) => {
                let _ = self.files.mark_board_run_started(
                    &project,
                    task_id,
                    &connected.connection.id,
                    crate::clock::now(),
                );
            }
            None => {}
        }
        Ok(Some(connected.secret))
    }

    /// Release the connection allocated for this claim's attempt, if one is still open: its
    /// secret works no more and a card still running on it goes back to waiting. Releasing
    /// again, or releasing an attempt that got no connection, does nothing.
    pub fn release(&self, claim: &Claim) {
        let Ok(Some(link)) = self.store.board_run_link_of(claim.work_id) else {
            return;
        };
        let project_id = match &link {
            BoardRunLink::Task { project_id, .. } | BoardRunLink::Request { project_id, .. } => {
                project_id
            }
        };
        let Ok(project) = project_id.parse::<ProjectId>() else {
            return;
        };
        let _ =
            self.files
                .release_run_connection(&project, claim.attempt_id.0, crate::clock::now());
    }
}

fn provider_tool(claim: &Claim) -> &'static str {
    match claim.provider {
        crate::system::scheduler::Provider::ClaudeCode => "claude-code",
        provider => provider.as_str(),
    }
}

#[cfg(test)]
#[path = "connection_tests.rs"]
mod tests;
