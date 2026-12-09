//! Forgetting the runs of a deleted owner once nothing of them is left to end.
//!
//! The rows of a run that ended stay as its history while its owner is there: the run log, the
//! run state, and the run summary are read from them. A card or an epic that was deleted has no
//! one to read them, so once its runs are all closed and its worktree is removed, its rows go.
//! The work item itself and its documents, plan revisions, and execution contracts stay: a
//! stored contract can never be deleted (see `foundation/database/schema.sql`), and the work item it belongs to is
//! closed, so it holds nothing and nothing lists it. The removed worktree row of an epic's run
//! stays too (removed or never made), so its key is never given to another epic.

use rusqlite::params;

use crate::system::{store::RuntimeError, store::RuntimeStore};

/// One owner of runs: a card (a positive number) or the run of an epic (its negative key).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOwnerRows {
    pub project_id: String,
    pub task_id: i64,
}

impl RuntimeStore {
    /// Every card or epic key that still has rows a purge would delete: of its runs, or of its
    /// worktree (the removed worktree row of an epic's run, which a purge keeps, does not count).
    pub fn owners_with_rows(&self) -> Result<Vec<RunOwnerRows>, RuntimeError> {
        self.read(|conn| {
            let mut statement = conn.prepare(
                "SELECT project_id, task_id FROM board_runs WHERE task_id IS NOT NULL
                 UNION
                 SELECT project_id, task_id FROM board_worktrees
                 WHERE task_id > 0 OR NOT (mode = 'worktree' AND state IN ('removed', 'failed'))
                 ORDER BY 1, 2",
            )?;
            let rows = statement
                .query_map([], |row| {
                    Ok(RunOwnerRows {
                        project_id: row.get(0)?,
                        task_id: row.get(1)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    /// Whether anything still goes by the number of a card or an epic's run: a work item that
    /// is not closed, or a git worktree whose folder is there (a worktree that failed to be
    /// made, or a run that works in the repository folder, holds nothing).
    pub fn run_key_in_use(&self, project: &str, key: i64) -> Result<bool, RuntimeError> {
        self.read(|conn| Ok(in_use(conn, project, key)?))
    }

    /// Delete the rows of the runs and the worktree of a deleted owner, unless something still
    /// goes by its number (checked again in the same transaction). Returns whether they went.
    pub fn purge_owner_rows(&self, project: &str, task: i64) -> Result<bool, RuntimeError> {
        self.write(|tx| {
            if in_use(tx, project, task)? {
                return Ok(false);
            }
            let works = "SELECT work_id FROM board_runs WHERE project_id = ?1 AND task_id = ?2";
            for table in [
                "scheduler_dispatches",
                "scheduler_waiting",
                "scheduler_workspaces",
                "scheduler_work",
            ] {
                tx.execute(
                    &format!("DELETE FROM {table} WHERE work_id IN ({works})"),
                    params![project, task],
                )?;
            }
            tx.execute(
                &format!(
                    "DELETE FROM attempts WHERE session_id IN
                         (SELECT id FROM sessions WHERE work_id IN ({works}))"
                ),
                params![project, task],
            )?;
            tx.execute(
                &format!("DELETE FROM sessions WHERE work_id IN ({works})"),
                params![project, task],
            )?;
            tx.execute(
                "DELETE FROM board_runs WHERE project_id = ?1 AND task_id = ?2",
                params![project, task],
            )?;
            // The git worktree of an epic's run, removed or never made, keeps its row: a new
            // epic's key is below every key a worktree holds, so the key, and the branch named
            // after it (which can outlive the worktree), is never given to another epic.
            let keep = if crate::system::runs::is_run_key(task) {
                " AND NOT (mode = 'worktree' AND state IN ('removed', 'failed'))"
            } else {
                ""
            };
            tx.execute(
                &format!(
                    "DELETE FROM board_worktrees WHERE project_id = ?1 AND task_id = ?2{keep}"
                ),
                params![project, task],
            )?;
            let owner = crate::system::runs::RunOwner::of_key(task).key();
            tx.execute(
                "DELETE FROM board_recovery WHERE project_id = ?1 AND owner = ?2",
                params![project, owner],
            )?;
            Ok(true)
        })
    }
}

fn in_use(conn: &rusqlite::Connection, project: &str, key: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM board_runs b JOIN work_items w ON w.id = b.work_id
                       WHERE b.project_id = ?1 AND b.task_id = ?2
                         AND w.lane NOT IN ('done', 'canceled'))
             OR EXISTS(SELECT 1 FROM board_worktrees
                       WHERE project_id = ?1 AND task_id = ?2 AND mode = 'worktree'
                         AND state IN ('creating', 'ready', 'in_use', 'retained', 'removing'))",
        params![project, key],
        |row| row.get(0),
    )
}
