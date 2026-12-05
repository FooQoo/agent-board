//! The one place a card's worktree goes from in use back to ready. A worktree is in use from the
//! moment a run is linked to its card (`link_board_run`); the end of a run, the finish of a card's
//! work, and the start-up reconcile all free it here.

use rusqlite::params;

use super::{RuntimeError, RuntimeStore, WorkId};

impl RuntimeStore {
    /// Frees a card's worktree that is marked in use when no run of the card holds it any more,
    /// as after a restart. Whether it was freed.
    pub fn release_unheld_worktree(
        &self,
        project_id: &str,
        task_id: i64,
    ) -> Result<bool, RuntimeError> {
        self.write(|tx| Ok(release_worktree(tx, project_id, task_id, None)? > 0))
    }
}

/// Frees the worktree of the card the run `ended` was started from, unless another run of the
/// card holds it (see [`release_worktree`]). A run that was not started from a card frees nothing.
pub(crate) fn release_worktree_after(
    conn: &rusqlite::Connection,
    ended: WorkId,
) -> rusqlite::Result<usize> {
    use rusqlite::OptionalExtension;
    let card: Option<(String, i64)> = conn
        .query_row(
            "SELECT project_id, task_id FROM board_runs
             WHERE work_id = ?1 AND task_id IS NOT NULL",
            [ended.0],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match card {
        Some((project_id, task_id)) => release_worktree(conn, &project_id, task_id, Some(ended)),
        None => Ok(0),
    }
}

/// The one place a card's worktree goes from in use back to ready. It stays in use while a run
/// of the card other than `ended` is queued or running (the rule of `board_run_state`), so the
/// end of an earlier run never frees the worktree a later run of the same card has just taken.
/// The number of rows changed: 0 or 1.
fn release_worktree(
    conn: &rusqlite::Connection,
    project_id: &str,
    task_id: i64,
    ended: Option<WorkId>,
) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE board_worktrees SET state = 'ready'
         WHERE project_id = ?1 AND task_id = ?2 AND state = 'in_use'
           AND NOT EXISTS (
               SELECT 1 FROM board_runs b JOIN work_items w ON w.id = b.work_id
               WHERE b.project_id = ?1 AND b.task_id = ?2 AND w.id IS NOT ?3
                 AND w.lane NOT IN ('done', 'canceled')
                 AND (w.phase IN ('ready', 'requested')
                      OR EXISTS (SELECT 1 FROM scheduler_dispatches d
                                 WHERE d.work_id = w.id AND d.state != 'released')))",
        params![project_id, task_id, ended.map(|work| work.0)],
    )
}
