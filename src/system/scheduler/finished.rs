//! Work items that outlived their card, and the rows they leave behind.
//!
//! A run that ends normally leaves its work item open (the card is not done yet), and a card
//! that is finished, archived, or deleted while its run is still recorded must not keep a session
//! slot or a workspace. The server's sweep finds such work with `open_card_works` and ends it
//! (see `system::cleanup`); `tidy_stale_rows` clears what no work still needs.

use rusqlite::OptionalExtension;

use super::SchedulerStore;
use crate::system::resources::reservation::{self, Reservation};
use crate::system::{store::RuntimeError, store::WorkId};

/// A work item started from a card, or from an epic, that is not finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenCardWork {
    pub work_id: WorkId,
    pub project_id: String,
    pub task_id: i64,
}

impl SchedulerStore {
    /// Every work item started from a card whose work item is not finished.
    pub fn open_card_works(&self) -> Result<Vec<OpenCardWork>, RuntimeError> {
        self.store.read(|connection| {
            let mut statement = connection.prepare(
                "SELECT w.id, b.project_id, b.task_id
                 FROM board_runs b
                 JOIN work_items w ON w.id = b.work_id
                 WHERE b.task_id IS NOT NULL AND w.lane NOT IN ('done', 'canceled')
                 ORDER BY w.id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok(OpenCardWork {
                    work_id: WorkId(row.get(0)?),
                    project_id: row.get(1)?,
                    task_id: row.get(2)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    /// The process of the dispatch that holds a session slot for `work`: `None` when no
    /// dispatch holds one, `Some(None)` while the dispatch has no process recorded yet (it is
    /// reserved or starting).
    pub fn held_process(
        &self,
        work: WorkId,
    ) -> Result<Option<Option<(u32, String)>>, RuntimeError> {
        self.store.read(|connection| {
            Ok(connection
                .query_row(
                    "SELECT pid, process_fingerprint FROM scheduler_dispatches
                     WHERE work_id = ?1 AND state != 'released'
                     ORDER BY attempt_id DESC LIMIT 1",
                    [work.0],
                    |row| {
                        let pid: Option<u32> = row.get(0)?;
                        let print: Option<String> = row.get(1)?;
                        Ok(pid.zip(print))
                    },
                )
                .optional()?)
        })
    }

    /// Clear the rows no work needs any more, and say how many changed:
    ///
    /// - An attempt left in `retry_wait` that nothing will retry becomes `failed`: a newer
    ///   attempt of its session exists, or its work item ran out of retries.
    /// - A workspace reservation of a finished work item is released, so it does not hold the
    ///   folder against the next run.
    ///
    /// The set of runs waiting for an answer (`scheduler_waiting`) is not touched here: the
    /// scheduler replaces the whole set on every pass (`set_waiting`), and a row of a finished
    /// work item counts for nothing, because its slot is already released.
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
            changed += reservation::release(tx, Reservation::Finished)?;
            Ok(changed)
        })
    }
}
