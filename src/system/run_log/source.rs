//! What a run's log stream needs to know about one work item: whether its run is still going,
//! how it ended, and which output files (one per attempt) hold its log.

use rusqlite::{OptionalExtension, params};

use crate::system::{store::RuntimeError, store::RuntimeStore, store::WorkId};

/// One attempt's output file: the attempt number and the provider that wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogAttempt {
    pub attempt_id: i64,
    pub provider: String,
}

/// The state of a run as the log stream reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunLogState {
    /// The run is queued or running, so more output can still arrive.
    pub live: bool,
    pub ended_at: Option<i64>,
    pub exit_code: Option<i64>,
    /// The attempts in the order they started.
    pub attempts: Vec<LogAttempt>,
}

type Head = (String, String, Option<i64>, Option<i64>, bool);

impl RuntimeStore {
    /// The card a work item was started from, if any, and its log state.
    pub fn run_log_state(&self, work: WorkId) -> Result<Option<RunLogState>, RuntimeError> {
        self.read(|conn| {
            let head: Option<Head> = conn
                .query_row(
                    "SELECT w.lane, w.phase, b.ended_at, b.exit_code,
                            EXISTS(SELECT 1 FROM scheduler_dispatches d
                                   WHERE d.work_id = w.id AND d.state != 'released')
                     FROM board_runs b JOIN work_items w ON w.id = b.work_id
                     WHERE b.work_id = ?1",
                    params![work.0],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                        ))
                    },
                )
                .optional()?;
            let Some((lane, phase, ended_at, exit_code, dispatched)) = head else {
                return Ok(None);
            };
            let open = lane != "done" && lane != "canceled";
            let live = open && (dispatched || phase == "ready");
            let mut statement = conn.prepare(
                "SELECT a.id, s.provider FROM attempts a JOIN sessions s ON s.id = a.session_id
                 WHERE s.work_id = ?1 ORDER BY a.id",
            )?;
            let attempts = statement
                .query_map(params![work.0], |row| {
                    Ok(LogAttempt {
                        attempt_id: row.get(0)?,
                        provider: row.get(1)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(Some(RunLogState {
                live,
                ended_at,
                exit_code,
                attempts,
            }))
        })
    }
}
