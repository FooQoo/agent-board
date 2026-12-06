//! A planning run that goes on to implementation: the request asked for it (`implement`), and
//! once the planning session ends the board records what followed.

use rusqlite::params;

use crate::system::{store::RuntimeError, store::RuntimeStore, store::WorkId};

/// A planning run that asked for implementation and whose follow-up is not decided yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingImplementation {
    pub work_id: i64,
    pub project_id: String,
    pub request_id: String,
    pub ended_at: i64,
    pub exit_code: Option<i64>,
    /// A person stopped the run (or set its request aside), so nothing follows it.
    pub stopped: bool,
}

impl RuntimeStore {
    /// Marks the planning run of `work_id` as one that goes on to implementation.
    pub fn mark_request_implement(&self, work_id: WorkId) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "UPDATE board_runs SET implement = 1 WHERE work_id = ?1 AND request_id IS NOT NULL",
                params![work_id.0],
            )?;
            Ok(())
        })
    }

    /// The ended planning runs that asked for implementation and have no follow-up yet.
    pub fn pending_implementations(&self) -> Result<Vec<PendingImplementation>, RuntimeError> {
        self.read(|conn| {
            let mut statement = conn.prepare(
                "SELECT work_id, project_id, request_id, ended_at, exit_code, stopped_at IS NOT NULL
                 FROM board_runs
                 WHERE implement = 1 AND follow_up_at IS NULL AND ended_at IS NOT NULL
                   AND request_id IS NOT NULL",
            )?;
            let rows = statement
                .query_map([], |row| {
                    Ok(PendingImplementation {
                        work_id: row.get(0)?,
                        project_id: row.get(1)?,
                        request_id: row.get(2)?,
                        ended_at: row.get(3)?,
                        exit_code: row.get(4)?,
                        stopped: row.get(5)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    /// Records what followed the planning run: the `reason` shown in the request and the card
    /// that was started, if any. Recorded once.
    pub fn record_follow_up(
        &self,
        work_id: i64,
        at: i64,
        reason: &str,
        task: Option<i64>,
    ) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "UPDATE board_runs SET follow_up_at = ?1, follow_up = ?2, follow_up_task = ?3
                 WHERE work_id = ?4 AND follow_up_at IS NULL",
                params![at, reason, task, work_id],
            )?;
            Ok(())
        })
    }
}
