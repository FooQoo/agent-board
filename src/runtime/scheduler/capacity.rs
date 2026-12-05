//! What holds a session slot or a workspace, and which holds a new run may wait behind.
//!
//! Planning sessions share their agent's slots with execution sessions and hold no exclusive
//! workspace. An execution session waiting for a person's answer frees its slot and keeps
//! its workspace reserved for any edits it may already have made.

use std::collections::HashSet;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::domain::ProjectId;
use crate::file_store::FileStore;

use super::SchedulerStore;
use crate::runtime::{RuntimeError, WorkId};

/// The agent whose session limit is currently full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentLimit {
    pub name: String,
    pub limit: u32,
}

impl std::fmt::Display for AgentLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Agent {} has reached its limit of {}.",
            self.name, self.limit
        )
    }
}

/// Why a run cannot start now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hold {
    /// A running session holds the slot or the workspace; the run can wait for it to end.
    Capacity(String),
    /// A paused or retry-waiting work item reserves the workspace until a person finishes
    /// or cancels it, so waiting would not help.
    Reserved(String),
}

/// SQL condition (with `{w}` for the work id column) true when the latest session of a work
/// item is a planning session.
pub(super) const PLANNING_ONLY: &str = "(SELECT s.phase FROM sessions s WHERE s.work_id = {w}
        ORDER BY s.id DESC LIMIT 1) = 'planning'";

impl SchedulerStore {
    /// Full capacity is calculated inside the same transaction as a claim when dispatching.
    pub(super) fn agent_limit_in(
        &self,
        connection: &Connection,
        project: &str,
        agent_id: Option<&str>,
    ) -> Result<Option<AgentLimit>, RuntimeError> {
        let Some(agent_id) = agent_id else {
            return Ok(None);
        };
        let shared = self
            .shared
            .as_ref()
            .ok_or(RuntimeError::InvalidInput("board registry required"))?;
        let project_id = project
            .parse::<ProjectId>()
            .map_err(|_| RuntimeError::InvalidInput("invalid board project id"))?;
        let agent = FileStore::open(shared)
            .registered_agent(&project_id, agent_id)
            .map_err(|error| RuntimeError::Io(std::io::Error::other(error.to_string())))?
            .ok_or(RuntimeError::NotFound("agent"))?;
        let busy: i64 = connection.query_row(
            "SELECT COUNT(*) FROM scheduler_dispatches d
             JOIN work_items w ON w.id = d.work_id
             WHERE d.state != 'released' AND w.project_id = ?1 AND d.agent_id = ?2
                AND d.work_id NOT IN (SELECT work_id FROM scheduler_waiting)",
            params![project, agent_id],
            |row| row.get(0),
        )?;
        let limit = agent.max_sessions.get();
        Ok((busy >= i64::from(limit)).then_some(AgentLimit {
            name: agent.name,
            limit,
        }))
    }

    /// The agent a run that has not started yet starts as: the one kept for a run without a card
    /// (`stored`), or else the agent of its card (`task_id`) as the card file names it now, so a
    /// change of the card's agent while the run waits reaches the run. `None` for a run with
    /// neither, and when the card cannot be read.
    pub(super) fn starting_agent(
        &self,
        project: &str,
        stored: Option<String>,
        task_id: Option<i64>,
    ) -> Option<String> {
        if stored.is_some() {
            return stored;
        }
        let task_id = task_id.filter(|id| !crate::runtime::is_run_key(*id))?;
        let shared = self.shared.as_ref()?;
        let project = project.parse::<ProjectId>().ok()?;
        FileStore::open(shared)
            .agent_of_card(&project, task_id)
            .ok()
            .flatten()
    }

    /// Current session limit preventing a queued run from starting.
    pub fn queued_agent_limit(&self, work: WorkId) -> Result<Option<AgentLimit>, RuntimeError> {
        self.store.read(|connection| {
            let target = connection
                .query_row(
                    "SELECT w.project_id, sw.agent_id,
                        (SELECT b.task_id FROM board_runs b WHERE b.work_id = w.id)
                 FROM work_items w
                 JOIN scheduler_work sw ON sw.work_id = w.id WHERE w.id = ?1
                   AND w.phase IN ('ready', 'requested')
                   AND NOT EXISTS (
                       SELECT 1 FROM scheduler_dispatches d
                       WHERE d.work_id = w.id AND d.state != 'released'
                   )",
                    [work.0],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, Option<String>>(1)?,
                            row.get::<_, Option<i64>>(2)?,
                        ))
                    },
                )
                .optional()?;
            match target {
                Some((project, stored, task_id)) => {
                    let agent = self.starting_agent(&project, stored, task_id);
                    self.agent_limit_in(connection, &project, agent.as_deref())
                }
                None => Ok(None),
            }
        })
    }
    /// Replaces the set of dispatched work items whose session waits for a person's answer.
    pub fn set_waiting(&self, work: &[WorkId]) -> Result<(), RuntimeError> {
        self.store.write(|tx| {
            tx.execute("DELETE FROM scheduler_waiting", [])?;
            for id in work {
                tx.execute(
                    "INSERT OR IGNORE INTO scheduler_waiting (work_id) VALUES (?1)",
                    [id.0],
                )?;
            }
            Ok(())
        })
    }

    /// Why a session of this agent in `workspace` (already canonical) cannot start now, or `None`.
    pub fn run_hold(
        &self,
        project: &ProjectId,
        agent_id: &str,
        workspace: &Path,
    ) -> Result<Option<Hold>, RuntimeError> {
        self.run_hold_except(project, agent_id, workspace, None)
    }

    /// [`run_hold`](Self::run_hold) without the reservation of the work item `except`: the run
    /// that waits to start and is about to give way to the one asked about.
    pub fn run_hold_except(
        &self,
        project: &ProjectId,
        agent_id: &str,
        workspace: &Path,
        except: Option<i64>,
    ) -> Result<Option<Hold>, RuntimeError> {
        let path = workspace.to_string_lossy().into_owned();
        self.store.read(|connection| {
            let mut statement = connection.prepare(&format!(
                "SELECT r.work_id, EXISTS(SELECT 1 FROM scheduler_dispatches d
                        WHERE d.work_id = r.work_id AND d.state != 'released')
                 FROM scheduler_workspaces r WHERE r.path = ?1
                   AND (?2 IS NULL OR r.work_id <> ?2) AND NOT {}",
                PLANNING_ONLY.replace("{w}", "r.work_id")
            ))?;
            let held = statement
                .query_map(rusqlite::params![&path, except], |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, bool>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let workspace_hold = held.into_iter().next().map(|(work, dispatched)| {
                if dispatched {
                    Hold::Capacity(
                        "This workspace is already in use by another Agent Board work item.".to_owned(),
                    )
                } else {
                    Hold::Reserved(format!(
                        "This workspace is reserved by paused Agent Board work item {work}; finish or cancel it first."
                    ))
                }
            });
            if matches!(workspace_hold, Some(Hold::Reserved(_))) {
                return Ok(workspace_hold);
            }
            if let Some(limit) = self.agent_limit_in(connection, project.as_str(), Some(agent_id))? {
                return Ok(Some(Hold::Capacity(limit.to_string())));
            }
            Ok(workspace_hold)
        })
    }

    /// The dispatched work items that wait for a person's answer.
    pub fn waiting_work(&self) -> Result<HashSet<i64>, RuntimeError> {
        self.store.read(|connection| {
            let mut statement = connection.prepare("SELECT work_id FROM scheduler_waiting")?;
            let ids = statement.query_map([], |row| row.get(0))?;
            Ok(ids.collect::<Result<HashSet<i64>, _>>()?)
        })
    }
}

impl crate::runtime::RuntimeStore {
    /// The agent an attempt runs as, fixed when it was reserved. IDs are scoped to the project.
    pub(super) fn attempt_agent(
        &self,
        attempt: super::AttemptId,
    ) -> Result<Option<String>, RuntimeError> {
        self.read(|connection| {
            Ok(connection
                .query_row(
                    "SELECT agent_id FROM scheduler_dispatches WHERE attempt_id = ?1",
                    [attempt.0],
                    |row| row.get(0),
                )
                .optional()?
                .flatten())
        })
    }
}
