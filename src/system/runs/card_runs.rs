//! Every run of a board card with the output files of each, which the card's whole log reads.

use rusqlite::params;

use crate::system::run_log::source::LogAttempt;
use crate::system::{runs::RunOwner, store::RuntimeError, store::RuntimeStore};

/// One run of a board card, as the card's whole log lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardRun {
    pub work_id: i64,
    /// The position among the card's runs, from 1.
    pub ordinal: u32,
    /// Epoch seconds when the run was linked to the card.
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub exit_code: Option<i64>,
    pub stopped: bool,
    pub live: bool,
    /// The run continued a provider session an earlier run saved.
    pub resumed: bool,
    pub attempts: Vec<LogAttempt>,
}

struct Head {
    work_id: i64,
    started_at: i64,
    ended_at: Option<i64>,
    exit_code: Option<i64>,
    stopped: bool,
    resume_failed: bool,
    dispatched: bool,
    lane: String,
    phase: String,
}

impl RuntimeStore {
    /// Every run of a board card in the order they started.
    pub fn card_runs(&self, project_id: &str, task_id: i64) -> Result<Vec<CardRun>, RuntimeError> {
        self.owner_runs(project_id, &RunOwner::Card(task_id))
    }

    /// Every run of an owner (a card, or the request whose planning run it is) in the order
    /// they started.
    pub fn owner_runs(
        &self,
        project_id: &str,
        owner: &RunOwner,
    ) -> Result<Vec<CardRun>, RuntimeError> {
        let (task_id, request_id) = owner.columns();
        self.read(|conn| {
            let mut heads = conn.prepare(
                "SELECT b.work_id, b.linked_at, b.ended_at, b.exit_code,
                        b.stopped_at IS NOT NULL, b.resume_failed_at IS NOT NULL,
                        EXISTS(SELECT 1 FROM scheduler_dispatches d
                               WHERE d.work_id = w.id AND d.state != 'released'),
                        w.lane, w.phase
                 FROM board_runs b JOIN work_items w ON w.id = b.work_id
                 WHERE b.project_id = ?1
                   AND ((?2 IS NOT NULL AND b.task_id = ?2)
                        OR (?3 IS NOT NULL AND b.request_id = ?3))
                 ORDER BY b.work_id",
            )?;
            let heads = heads
                .query_map(params![project_id, task_id, request_id], |row| {
                    Ok(Head {
                        work_id: row.get(0)?,
                        started_at: row.get(1)?,
                        ended_at: row.get(2)?,
                        exit_code: row.get(3)?,
                        stopped: row.get(4)?,
                        resume_failed: row.get(5)?,
                        dispatched: row.get(6)?,
                        lane: row.get(7)?,
                        phase: row.get(8)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut sessions = conn.prepare(
                "SELECT a.id, s.provider, s.native_id IS NOT NULL
                 FROM sessions s LEFT JOIN attempts a ON a.session_id = s.id
                 WHERE s.work_id = ?1 ORDER BY s.id, a.id",
            )?;
            let mut runs = Vec::with_capacity(heads.len());
            // An earlier run saved a provider session the next run can resume.
            let mut saved = false;
            for (index, head) in heads.into_iter().enumerate() {
                let open = head.lane != "done" && head.lane != "canceled";
                let live =
                    open && (head.dispatched || head.phase == "ready" || head.phase == "requested");
                let mut attempts = Vec::new();
                let mut has_native = false;
                let rows = sessions.query_map(params![head.work_id], |row| {
                    Ok((
                        row.get::<_, Option<i64>>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, bool>(2)?,
                    ))
                })?;
                for row in rows {
                    let (attempt, provider, native) = row?;
                    has_native |= native;
                    if let Some(attempt_id) = attempt {
                        attempts.push(LogAttempt {
                            attempt_id,
                            provider,
                        });
                    }
                }
                let resumed = saved && !head.resume_failed;
                if head.resume_failed {
                    saved = false;
                }
                saved |= has_native;
                runs.push(CardRun {
                    work_id: head.work_id,
                    ordinal: index as u32 + 1,
                    started_at: head.started_at,
                    ended_at: head.ended_at,
                    exit_code: head.exit_code,
                    stopped: head.stopped,
                    live,
                    resumed,
                    attempts,
                });
            }
            Ok(runs)
        })
    }
}
