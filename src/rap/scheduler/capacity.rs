//! What holds a session slot or a workspace, and which holds a new run may wait behind.
//!
//! Two kinds of session hold less than they look like they do:
//!
//! - A planning session is read-only ("Do not modify files"), so it never keeps a workspace
//!   reservation against another session, and it is counted against its own small allowance
//!   instead of the execution slots (`max_sessions`).
//! - An execution session that waits for a person's answer gives its execution slot back,
//!   because it runs nothing meanwhile. It keeps its workspace: the scheduler cannot tell
//!   whether it has already edited files, and a second session writing into the same tree
//!   could clash with those edits, so the workspace stays reserved for it.

use std::collections::HashSet;
use std::path::Path;

use rusqlite::Connection;

use super::SchedulerStore;
use crate::rap::{RapError, SessionPhase, WorkId};

/// How many read-only planning sessions may run at once, whatever `max_sessions` is.
pub(crate) const PLANNING_SESSIONS: i64 = 2;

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

/// The dispatched sessions that count against the execution slots and against the planning
/// allowance. A session that waits for a person's answer is left out of the first count.
pub(super) fn busy_counts(connection: &Connection) -> Result<(i64, i64), RapError> {
    let count = |phase: &str, skip_waiting: bool| -> Result<i64, RapError> {
        let waiting = if skip_waiting {
            "AND d.work_id NOT IN (SELECT work_id FROM scheduler_waiting)"
        } else {
            ""
        };
        Ok(connection.query_row(
            &format!(
                "SELECT COUNT(*) FROM scheduler_dispatches d
                 JOIN attempts a ON a.id = d.attempt_id
                 JOIN sessions s ON s.id = a.session_id
                 WHERE d.state != 'released' AND s.phase = ?1 {waiting}"
            ),
            [phase],
            |row| row.get(0),
        )?)
    };
    Ok((count("execution", true)?, count("planning", false)?))
}

impl SchedulerStore {
    /// Replaces the set of dispatched work items whose session waits for a person's answer.
    pub fn set_waiting(&self, work: &[WorkId]) -> Result<(), RapError> {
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

    /// Why a session of `phase` in `workspace` (already canonical) cannot start now, or `None`.
    pub fn run_hold(
        &self,
        phase: SessionPhase,
        workspace: &Path,
    ) -> Result<Option<Hold>, RapError> {
        let max = i64::from(self.settings()?.max_sessions.get());
        let path = workspace.to_string_lossy().into_owned();
        self.store.read(|connection| {
            let (execution, planning) = busy_counts(connection)?;
            if phase == SessionPhase::Execution && execution >= max {
                return Ok(Some(Hold::Capacity(
                    "Another RAP session is already running.".to_owned(),
                )));
            }
            if phase == SessionPhase::Planning && planning >= PLANNING_SESSIONS {
                return Ok(Some(Hold::Capacity(
                    "Planning sessions are already running.".to_owned(),
                )));
            }
            let mut statement = connection.prepare(&format!(
                "SELECT r.work_id, EXISTS(SELECT 1 FROM scheduler_dispatches d
                        WHERE d.work_id = r.work_id AND d.state != 'released')
                 FROM scheduler_workspaces r WHERE r.path = ?1 AND NOT {}",
                PLANNING_ONLY.replace("{w}", "r.work_id")
            ))?;
            let held = statement
                .query_map([&path], |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, bool>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(held.into_iter().next().map(|(work, dispatched)| {
                if dispatched {
                    Hold::Capacity(
                        "This workspace is already in use by another RAP work item.".to_owned(),
                    )
                } else {
                    Hold::Reserved(format!(
                        "This workspace is reserved by paused RAP work item {work}; finish or cancel it first."
                    ))
                }
            }))
        })
    }

    /// The dispatched work items that wait for a person's answer.
    pub fn waiting_work(&self) -> Result<HashSet<i64>, RapError> {
        self.store.read(|connection| {
            let mut statement = connection.prepare("SELECT work_id FROM scheduler_waiting")?;
            let ids = statement.query_map([], |row| row.get(0))?;
            Ok(ids.collect::<Result<HashSet<i64>, _>>()?)
        })
    }
}
