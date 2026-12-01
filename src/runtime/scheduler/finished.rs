//! Work items that outlived their card, and the rows they leave behind.
//!
//! A run that ends normally leaves its work item open (the card is not done yet), and a card
//! that is finished, archived, or deleted while its run is still recorded must not keep a session
//! slot or a workspace. The server's sweep finds such work with `open_card_works`, stops a live
//! process, and calls `finish_card_work`; `tidy_stale_rows` clears what no work still needs.

use rusqlite::params;

use super::SchedulerStore;
use crate::runtime::{RuntimeError, WorkId};

/// A work item started from a card that is not finished, with the process it still holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenCardWork {
    pub work_id: WorkId,
    pub project_id: String,
    pub task_id: i64,
    /// The recorded process and its fingerprint, while a dispatch holds a session slot.
    pub process: Option<(u32, String)>,
}

impl SchedulerStore {
    /// Every work item started from a card whose work item is not finished.
    pub fn open_card_works(&self) -> Result<Vec<OpenCardWork>, RuntimeError> {
        self.store.read(|connection| {
            let mut statement = connection.prepare(
                "SELECT w.id, b.project_id, b.task_id, d.pid, d.process_fingerprint
                 FROM board_runs b
                 JOIN work_items w ON w.id = b.work_id
                 LEFT JOIN scheduler_dispatches d ON d.work_id = w.id AND d.state != 'released'
                 WHERE b.task_id IS NOT NULL AND w.lane NOT IN ('done', 'canceled')
                 ORDER BY w.id",
            )?;
            let rows = statement.query_map([], |row| {
                let pid: Option<u32> = row.get(3)?;
                let print: Option<String> = row.get(4)?;
                Ok(OpenCardWork {
                    work_id: WorkId(row.get(0)?),
                    project_id: row.get(1)?,
                    task_id: row.get(2)?,
                    process: pid.zip(print),
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    /// Finish the work item of a card that is done, archived, or deleted: its slot, its
    /// reservation, its wait, and the use of its worktree are released and its attempts end. The
    /// caller has stopped the process, if one was alive.
    pub fn finish_card_work(&self, work: WorkId, now: i64) -> Result<(), RuntimeError> {
        self.store.write(|tx| {
            tx.execute(
                "UPDATE scheduler_dispatches SET state = 'released'
                 WHERE work_id = ?1 AND state != 'released'",
                [work.0],
            )?;
            tx.execute(
                "UPDATE attempts SET state = 'failed'
                 WHERE state IN ('queued', 'starting', 'running', 'stopping', 'suspended',
                                 'retry_wait', 'unknown')
                   AND session_id IN (SELECT id FROM sessions WHERE work_id = ?1)",
                [work.0],
            )?;
            tx.execute(
                "DELETE FROM scheduler_workspaces WHERE work_id = ?1",
                [work.0],
            )?;
            tx.execute("DELETE FROM scheduler_waiting WHERE work_id = ?1", [work.0])?;
            tx.execute(
                "UPDATE scheduler_work SET waiting_reason = NULL, retry_at = NULL, retry_count = 0
                 WHERE work_id = ?1",
                [work.0],
            )?;
            tx.execute(
                "UPDATE board_runs SET ended_at = COALESCE(ended_at, ?2) WHERE work_id = ?1",
                params![work.0, now],
            )?;
            tx.execute(
                "UPDATE board_worktrees SET state = 'ready'
                 WHERE state = 'in_use' AND (project_id, task_id) =
                    (SELECT project_id, task_id FROM board_runs WHERE work_id = ?1)",
                [work.0],
            )?;
            tx.execute(
                "UPDATE work_items SET lane = 'done', phase = 'completed', version = version + 1
                 WHERE id = ?1 AND lane NOT IN ('done', 'canceled')",
                [work.0],
            )?;
            Ok(())
        })
    }

    /// Clear the rows no work needs any more, and say how many changed:
    ///
    /// - An attempt left in `retry_wait` that nothing will retry becomes `failed`: a newer
    ///   attempt of its session exists, or its work item ran out of retries.
    /// - A workspace reservation or a wait of a finished work item is deleted, so it does not hold
    ///   the folder against the next run.
    pub fn tidy_stale_rows(&self) -> Result<usize, RuntimeError> {
        self.store.write(|tx| {
            let mut changed = tx.execute(
                "UPDATE attempts SET state = 'failed'
                 WHERE state = 'retry_wait'
                   AND (EXISTS (SELECT 1 FROM attempts newer
                                WHERE newer.session_id = attempts.session_id
                                  AND newer.epoch > attempts.epoch)
                        OR session_id IN (
                            SELECT s.id FROM sessions s
                            JOIN scheduler_work sw ON sw.work_id = s.work_id
                            WHERE sw.waiting_reason = 'retry_exhausted'))",
                [],
            )?;
            changed += tx.execute(
                "DELETE FROM scheduler_workspaces WHERE work_id IN
                    (SELECT id FROM work_items WHERE lane IN ('done', 'canceled'))",
                [],
            )?;
            changed += tx.execute(
                "DELETE FROM scheduler_waiting WHERE work_id IN
                    (SELECT id FROM work_items WHERE lane IN ('done', 'canceled'))",
                [],
            )?;
            Ok(changed)
        })
    }
}
