//! The rows a run that ends gives back, in one transaction.

use rusqlite::{Transaction, params};

use super::RunEnd;
use crate::system::resources::reservation::{self, Reservation};
use crate::system::resources::worktree::{self, Worktree};
use crate::system::{store::RuntimeError, store::RuntimeStore, store::WorkId};

/// Whether a run's end time is kept when it has one, or replaced.
#[derive(Clone, Copy)]
pub(crate) enum EndTime {
    /// The first end stays: a run that a person stopped, or whose card finished, after its
    /// process had already left, keeps the time it left.
    Keep,
    /// The latest exit of the process wins: a run retried in the same work item ends when its
    /// last attempt does.
    Latest,
}

/// Record when the run of `work` ended. A work item that was not started from the board has no
/// row, so this does nothing for it. The one place the end time of a run is written.
pub(crate) fn stamp_end(
    tx: &Transaction<'_>,
    work: WorkId,
    at: i64,
    time: EndTime,
) -> rusqlite::Result<()> {
    let sql = match time {
        EndTime::Keep => {
            "UPDATE board_runs SET ended_at = COALESCE(ended_at, ?1) WHERE work_id = ?2"
        }
        EndTime::Latest => "UPDATE board_runs SET ended_at = ?1 WHERE work_id = ?2",
    };
    tx.execute(sql, params![at, work.0])?;
    Ok(())
}

impl RuntimeStore {
    /// Close the work item of a run that ends as `end`, and give back what it holds: its
    /// attempts end, its workspace reservation, its wait for an answer or a retry, and the use
    /// of its card's worktree are released, and its end time is set. A run a person stopped
    /// keeps the stop, so it is never retried or resumed.
    ///
    /// Nothing changes while a dispatch of the work still holds a session slot: the slot is
    /// the worker's to release once it has seen the process leave, because only then is its
    /// connection released and its child collected. Returns whether the work was closed.
    pub(crate) fn finish_run(
        &self,
        work: WorkId,
        now: i64,
        end: RunEnd,
    ) -> Result<bool, RuntimeError> {
        self.write(|tx| Self::finish_run_in(tx, work, now, end))
    }

    /// [`finish_run`](Self::finish_run) inside the caller's transaction, so a run that gives way
    /// to another is closed together with the registration of the run that takes its place.
    pub(crate) fn finish_run_in(
        tx: &Transaction<'_>,
        work: WorkId,
        now: i64,
        end: RunEnd,
    ) -> Result<bool, RuntimeError> {
        let dispatched: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM scheduler_dispatches
                           WHERE work_id = ?1 AND state != 'released')",
            [work.0],
            |row| row.get(0),
        )?;
        if dispatched {
            return Ok(false);
        }
        tx.execute(
            "UPDATE attempts SET state = 'failed'
                 WHERE state IN ('queued', 'starting', 'running', 'stopping', 'suspended',
                                 'retry_wait', 'unknown')
                   AND session_id IN (SELECT id FROM sessions WHERE work_id = ?1)",
            [work.0],
        )?;
        reservation::release(tx, Reservation::Work(work))?;
        tx.execute(
            "UPDATE scheduler_work SET waiting_reason = NULL, retry_at = NULL, retry_count = 0
                 WHERE work_id = ?1",
            [work.0],
        )?;
        tx.execute("DELETE FROM scheduler_waiting WHERE work_id = ?1", [work.0])?;
        if end == RunEnd::Stopped {
            tx.execute(
                "UPDATE board_runs SET stopped_at = COALESCE(stopped_at, ?1) WHERE work_id = ?2",
                params![now, work.0],
            )?;
        }
        // A run that gives way to another never ended as a run of its own: the next run of
        // the card is what its state shows.
        if end != RunEnd::Replaced {
            stamp_end(tx, work, now, EndTime::Keep)?;
        }
        worktree::release(tx, Worktree::After(work))?;
        let (lane, phase) = match end {
            RunEnd::Finished | RunEnd::Deleted => ("done", "completed"),
            RunEnd::Stopped | RunEnd::Replaced => ("canceled", "canceled"),
        };
        tx.execute(
            "UPDATE work_items SET lane = ?1, phase = ?2, version = version + 1
                 WHERE id = ?3 AND lane NOT IN ('done', 'canceled')",
            params![lane, phase, work.0],
        )?;
        Ok(true)
    }

    /// The attempts of `work`: the board opened one connection for each, at most.
    pub(crate) fn attempts_of(&self, work: WorkId) -> Result<Vec<i64>, RuntimeError> {
        self.read(|conn| {
            let mut statement = conn.prepare(
                "SELECT a.id FROM attempts a JOIN sessions s ON s.id = a.session_id
                 WHERE s.work_id = ?1 ORDER BY a.id",
            )?;
            let ids = statement.query_map([work.0], |row| row.get(0))?;
            Ok(ids.collect::<rusqlite::Result<Vec<i64>>>()?)
        })
    }

    /// Forget everything the automatic recovery counted for an owner that was deleted, the
    /// question it raised included.
    pub(crate) fn forget_recovery(
        &self,
        project: &str,
        owner: &crate::system::runs::RunOwner,
    ) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "DELETE FROM board_recovery WHERE project_id = ?1 AND owner = ?2",
                params![project, owner.key()],
            )?;
            Ok(())
        })
    }
}
