//! The connection a session started from a board task works under.
//!
//! The board opens it just before it launches the session and revokes it when the session
//! ends, so the session can update its own card with `agboard`. The
//! secret exists only in the value handed to the launcher; the board keeps its digest.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use super::Claim;
use super::runner::AdapterError;
use crate::domain::ProjectId;
use crate::file_store::{FileStore, RunScope};
use crate::runtime::{BoardRunLink, RuntimeStore, is_run_key};

/// Opens and revokes the connections of board-started sessions, one per attempt.
pub struct BoardSessions {
    files: FileStore,
    store: RuntimeStore,
    open: Mutex<HashMap<i64, (ProjectId, String)>>,
}

impl BoardSessions {
    pub fn new(shared: &Path, store: RuntimeStore) -> Self {
        Self {
            files: FileStore::open(shared),
            store,
            open: Mutex::new(HashMap::new()),
        }
    }

    /// Open the connection for the agent of the board task this claim was started from, and put
    /// its card in Doing and running on it. A work item that was not started from a board task,
    /// or whose card has no agent, gets none; the planning run of a request changes no card.
    pub fn open(&self, claim: &Claim) -> Result<Option<String>, AdapterError> {
        let failed = |e: &dyn std::fmt::Display| AdapterError::Failed(e.to_string());
        let Some(link) = self
            .store
            .board_run_link_of(claim.work_id)
            .map_err(|e| failed(&e))?
        else {
            return Ok(None);
        };
        let configured = self
            .store
            .run_agent(claim.work_id)
            .map_err(|e| failed(&e))?;
        let request_id = match &link {
            BoardRunLink::Request { request_id, .. } => Some(request_id.clone()),
            BoardRunLink::Task { .. } => None,
        };
        let (project, agent_id, card) = match link {
            // The run of an epic has no card: it works as the agent the board configured for it,
            // and the cards it does are the agent's to move.
            BoardRunLink::Task {
                project_id,
                task_id,
            } if is_run_key(task_id) => {
                let project = project_id.parse::<ProjectId>().map_err(|e| failed(&e))?;
                let Some(agent_id) = configured else {
                    return Ok(None);
                };
                (project, agent_id, Some(task_id))
            }
            BoardRunLink::Task {
                project_id,
                task_id,
            } => {
                let project = project_id.parse::<ProjectId>().map_err(|e| failed(&e))?;
                let task = crate::runtime::run_state::view::task(&self.files, &project, task_id)
                    .map_err(|e| failed(&e))?;
                let Some(agent_id) = configured.or(task.agent_id) else {
                    return Ok(None);
                };
                (project, agent_id, Some(task_id))
            }
            // The planning run of a request has no card: it works as the first agent with the
            // planning role.
            BoardRunLink::Request { project_id, .. } => {
                let project = project_id.parse::<ProjectId>().map_err(|e| failed(&e))?;
                if let Some(agent_id) = configured {
                    (project, agent_id, None)
                } else {
                    let agent_id = match self.files.planning_agent(&project) {
                        Ok(crate::file_store::PlanningAgent::Ready { agent_id, .. }) => agent_id,
                        Ok(crate::file_store::PlanningAgent::NoTool { .. })
                        | Err(crate::error::CliError::NoAgentForRole { .. }) => return Ok(None),
                        Err(e) => return Err(failed(&e)),
                    };
                    (project, agent_id, None)
                }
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
        self.open
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(claim.attempt_id.0, (project, connected.connection.id));
        Ok(Some(connected.secret))
    }

    /// Add a note to the history of the card this claim was started from, in the card's
    /// language. A work item without a card, or a card that takes no note, is left as it is.
    pub fn note_on_card(&self, claim: &Claim, english: &str, japanese: &str) {
        let Ok(Some(BoardRunLink::Task {
            project_id,
            task_id,
        })) = self.store.board_run_link_of(claim.work_id)
        else {
            return;
        };
        if is_run_key(task_id) {
            return;
        }
        let Ok(project) = project_id.parse::<ProjectId>() else {
            return;
        };
        let _ = self.files.add_localized_history(
            &project,
            task_id,
            english,
            japanese,
            crate::clock::now(),
        );
    }

    /// How many history entries and results the card this claim was started from has: it grows
    /// when the run records progress. `None` for a work item without a card.
    pub fn card_records(&self, claim: &Claim) -> Option<usize> {
        let Ok(Some(BoardRunLink::Task {
            project_id,
            task_id,
        })) = self.store.board_run_link_of(claim.work_id)
        else {
            return None;
        };
        let project = project_id.parse::<ProjectId>().ok()?;
        if is_run_key(task_id) {
            // An epic's run records on its cards: the sum of theirs grows with its progress.
            let epic = self.store.epic_of_run_key(&project_id, task_id).ok()??;
            let board = crate::runtime::run_state::view::board(&self.files, &project).ok()?;
            return Some(
                board
                    .tasks
                    .iter()
                    .filter(|task| task.epic_id.as_deref() == Some(epic.as_str()))
                    .map(|task| task.history.len() + task.results.len())
                    .sum(),
            );
        }
        let task = crate::runtime::run_state::view::task(&self.files, &project, task_id).ok()?;
        Some(task.history.len() + task.results.len())
    }

    /// Revoke the connection opened for this attempt, if any: its secret works no more and a
    /// card still running on it goes back to waiting.
    pub fn close(&self, claim: &Claim) {
        let opened = self
            .open
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&claim.attempt_id.0);
        if let Some((project, connection)) = opened {
            let _ = self
                .files
                .revoke_board_connection(&project, &connection, crate::clock::now());
        }
    }
}

fn provider_tool(claim: &Claim) -> &'static str {
    match claim.provider {
        super::Provider::ClaudeCode => "claude-code",
        provider => provider.as_str(),
    }
}
