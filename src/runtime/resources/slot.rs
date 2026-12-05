//! The session slot of a run: a dispatch row that counts against its agent's limit while it is
//! not released. The scheduler allocates it when it claims a run and releases it when the run's
//! process has stopped, when the claim is given back before a start, or when the run's work is
//! finished.

use rusqlite::{Connection, params};

use crate::runtime::{AttemptId, WorkId};

/// The dispatch states of an attempt whose start has begun.
const STARTED: &str = "'starting', 'running', 'stopping', 'unknown'";

/// Allocate the slot of `attempt`: a reserved dispatch of `work` for `agent`, the agent whose
/// limit it counts against.
pub(crate) fn allocate(
    conn: &Connection,
    attempt: AttemptId,
    work: WorkId,
    agent: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO scheduler_dispatches (attempt_id, work_id, agent_id, state)
         VALUES (?1, ?2, ?3, 'reserved')",
        params![attempt.0, work.0, agent],
    )?;
    Ok(())
}

/// Which slot a release gives back.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Slot {
    /// The slot of an attempt that was claimed but never started.
    Unstarted { attempt: AttemptId, work: WorkId },
    /// The slot of an attempt whose start began, after its process has stopped.
    Stopped { attempt: AttemptId, work: WorkId },
    /// Any slot the work still holds: the work is finished.
    Work(WorkId),
}

/// Release `slot`, and return how many dispatches it released. A caller that releases the
/// slot of one attempt checks that the answer is 1: anything else is a stale claim.
pub(crate) fn release(conn: &Connection, slot: Slot) -> rusqlite::Result<usize> {
    match slot {
        Slot::Unstarted { attempt, work } => conn.execute(
            "UPDATE scheduler_dispatches SET state = 'released'
             WHERE attempt_id = ?1 AND work_id = ?2 AND state = 'reserved'",
            params![attempt.0, work.0],
        ),
        Slot::Stopped { attempt, work } => conn.execute(
            &format!(
                "UPDATE scheduler_dispatches SET state = 'released'
                 WHERE attempt_id = ?1 AND work_id = ?2 AND state IN ({STARTED})"
            ),
            params![attempt.0, work.0],
        ),
        Slot::Work(work) => conn.execute(
            "UPDATE scheduler_dispatches SET state = 'released'
             WHERE work_id = ?1 AND state != 'released'",
            [work.0],
        ),
    }
}
