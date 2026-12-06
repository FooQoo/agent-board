//! The use of a card's worktree by its runs. A worktree is in use from the moment a run is
//! linked to its card (`link_board_run`) until no run of the card is queued or running; the end
//! of a run, the finish of a card's work, and the start-up reconcile release it here. Making,
//! keeping, and removing the folder itself is the worktree manager's (`system::worktree`).

use rusqlite::{Connection, OptionalExtension, params};

use crate::system::{store::RuntimeError, store::RuntimeStore, store::WorkId};

/// Allocate the card's worktree to its new run: a ready or retained worktree becomes in use. A
/// card that works in its folder, or whose worktree is not made yet, has nothing to mark.
pub(crate) fn allocate(conn: &Connection, project_id: &str, task_id: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE board_worktrees SET state = 'in_use'
         WHERE project_id = ?1 AND task_id = ?2 AND mode = 'worktree'
           AND state IN ('ready', 'retained')",
        params![project_id, task_id],
    )?;
    Ok(())
}

/// Which use of a worktree a release ends.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Worktree<'a> {
    /// The use by the run `ended`: the worktree of the card it was started from. A run that was
    /// not started from a card releases nothing.
    After(WorkId),
    /// A worktree marked in use that no run of the card holds any more, as after a restart.
    Unheld { project_id: &'a str, task_id: i64 },
}

/// Release the worktree back to ready, unless a run of the card other than the one that ended
/// is queued or running (the rule of `board_run_state`): so the end of an earlier run never
/// frees the worktree a later run of the same card has just taken. The number of rows changed:
/// 0 or 1.
pub(crate) fn release(conn: &Connection, which: Worktree<'_>) -> rusqlite::Result<usize> {
    let (project_id, task_id, ended) = match which {
        Worktree::After(ended) => {
            let card: Option<(String, i64)> = conn
                .query_row(
                    "SELECT project_id, task_id FROM board_runs
                     WHERE work_id = ?1 AND task_id IS NOT NULL",
                    [ended.0],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            match card {
                Some((project_id, task_id)) => (project_id, task_id, Some(ended)),
                None => return Ok(0),
            }
        }
        Worktree::Unheld {
            project_id,
            task_id,
        } => (project_id.to_owned(), task_id, None),
    };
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

impl RuntimeStore {
    /// Frees a card's worktree that is marked in use when no run of the card holds it any more,
    /// as after a restart. Whether it was freed.
    pub fn release_unheld_worktree(
        &self,
        project_id: &str,
        task_id: i64,
    ) -> Result<bool, RuntimeError> {
        self.write(|tx| {
            Ok(release(
                tx,
                Worktree::Unheld {
                    project_id,
                    task_id,
                },
            )? > 0)
        })
    }
}
