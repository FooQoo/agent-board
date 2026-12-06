//! The workspace reservation of a run: a row that keeps another run out of the same folder.
//!
//! An execution that stops half way keeps its reservation, because it may have edited files a
//! second session could clash with; a planning session only reads, so its reservation keeps
//! nobody out (see `PLANNING_ONLY`) and is dropped once no dispatch holds it.

use rusqlite::{Connection, params};

use crate::system::{store::AttemptId, store::WorkId};

/// SQL condition (with `{w}` for the work id column) true when the latest session of a work
/// item is a planning session.
pub(crate) const PLANNING_ONLY: &str = "(SELECT s.phase FROM sessions s WHERE s.work_id = {w}
        ORDER BY s.id DESC LIMIT 1) = 'planning'";

/// Allocate the reservation of `work` for the folder at `path`, whose identity is
/// `fingerprint`. A work item that still holds one from an earlier attempt keeps it.
pub(crate) fn allocate(
    conn: &Connection,
    work: WorkId,
    path: &str,
    fingerprint: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO scheduler_workspaces (work_id, path, fingerprint)
         VALUES (?1, ?2, ?3) ON CONFLICT(work_id) DO NOTHING",
        params![work.0, path, fingerprint],
    )?;
    Ok(())
}

/// Which reservations a release drops.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Reservation {
    /// The reservation of a work item that ended, was canceled, or is finished.
    Work(WorkId),
    /// The reservation of a work item whose claim by `attempt` was given back, unless another
    /// attempt of it is suspended or waits to be retried: that attempt may have written to the
    /// folder, so the reservation passes on to its next start.
    Unclaimed { work: WorkId, attempt: AttemptId },
    /// The reservations of every finished or canceled work item.
    Finished,
    /// The reservations of every planning run that no dispatch holds.
    IdlePlanning,
}

/// Drop the reservations `which` names, and return how many were dropped.
pub(crate) fn release(conn: &Connection, which: Reservation) -> rusqlite::Result<usize> {
    match which {
        Reservation::Work(work) => conn.execute(
            "DELETE FROM scheduler_workspaces WHERE work_id = ?1",
            [work.0],
        ),
        Reservation::Unclaimed { work, attempt } => conn.execute(
            "DELETE FROM scheduler_workspaces WHERE work_id = ?1 AND NOT EXISTS (
                SELECT 1 FROM scheduler_dispatches d JOIN attempts a ON a.id = d.attempt_id
                WHERE d.work_id = ?1 AND d.attempt_id <> ?2
                  AND a.state IN ('suspended', 'retry_wait')
             )",
            params![work.0, attempt.0],
        ),
        Reservation::Finished => conn.execute(
            "DELETE FROM scheduler_workspaces WHERE work_id IN
                (SELECT id FROM work_items WHERE lane IN ('done', 'canceled'))",
            [],
        ),
        Reservation::IdlePlanning => conn.execute(
            &format!(
                "DELETE FROM scheduler_workspaces WHERE work_id IN (
                    SELECT r.work_id FROM scheduler_workspaces r
                    WHERE {} AND NOT EXISTS (
                        SELECT 1 FROM scheduler_dispatches d
                        WHERE d.work_id = r.work_id AND d.state != 'released'
                    )
                 )",
                PLANNING_ONLY.replace("{w}", "r.work_id")
            ),
            [],
        ),
    }
}
