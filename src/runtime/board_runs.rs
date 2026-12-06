use rusqlite::params;
use serde::Serialize;

use super::{RunOwner, RuntimeError, RuntimeStore, SessionPhase, WorkId};

/// Where the latest run started from a board task stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardRunState {
    /// `none`, `queued`, `running`, or `ended`.
    pub state: &'static str,
    pub work_id: Option<i64>,
    pub ended_at: Option<i64>,
    /// The exit code of the provider process; `None` when it was killed by a signal.
    pub exit_code: Option<i64>,
    /// Tools the provider reported as denied by its permission settings.
    pub denied_tools: Vec<String>,
    /// Whether a person stopped this run. The card's session stays saved, so a note resumes it.
    pub stopped: bool,
    /// The session of the run that is active now; `None` when the run is queued or ended.
    pub session: Option<RunSession>,
}

/// The provider session of a card's active run: what a person or the server needs to find
/// the child process again, whatever has happened to the server since it started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSession {
    pub work_id: i64,
    /// `planning` or `execution`.
    pub phase: String,
    /// The id the provider reported for the session; `None` until it has printed one.
    pub native_id: Option<String>,
    /// The process id of the child, and the fingerprint (id plus start time) that proves a
    /// process with this id is still that child.
    pub pid: Option<u32>,
    pub fingerprint: Option<String>,
    /// The dispatch state: `reserved`, `starting`, `running`, `stopping`, or `unknown`.
    pub state: String,
}

impl BoardRunState {
    fn none() -> Self {
        Self {
            state: "none",
            work_id: None,
            ended_at: None,
            exit_code: None,
            denied_tools: Vec::new(),
            stopped: false,
            session: None,
        }
    }
}

/// What [`RuntimeStore::register_card_run`] records.
pub struct CardRunRecord<'a> {
    pub work: super::NewWork<'a>,
    /// The card's number, or the run key of an epic's run.
    pub task_id: i64,
    pub provider: super::scheduler::Provider,
    /// The agent the run keeps; `None` for a card's run that starts as the card's agent.
    pub kept_agent: Option<&'a str>,
    /// The first message, authorized for direct execution.
    pub brief: &'a [u8],
    pub authorized_by: &'a str,
    pub now: i64,
    /// The provider and the id of the saved session the run resumes.
    pub resume: Option<(&'a str, &'a str)>,
}

type RunRow = (
    i64,
    String,
    String,
    Option<i64>,
    Option<i64>,
    String,
    Option<i64>,
    bool,
);

impl RuntimeStore {
    /// Links a work item to the board task it was started from.
    pub fn link_board_run(
        &self,
        work_id: WorkId,
        project_id: &str,
        task_id: i64,
    ) -> Result<(), RuntimeError> {
        self.write(|tx| Self::link_board_run_in(tx, work_id, project_id, task_id))
    }

    /// [`RuntimeStore::link_board_run`] inside a transaction the caller holds.
    pub(crate) fn link_board_run_in(
        tx: &rusqlite::Transaction<'_>,
        work_id: WorkId,
        project_id: &str,
        task_id: i64,
    ) -> Result<(), RuntimeError> {
        tx.execute(
            "INSERT INTO board_runs (work_id, project_id, task_id) VALUES (?1, ?2, ?3)",
            params![work_id.0, project_id, task_id],
        )?;
        // The card's worktree is in use from the moment a run is linked to the card.
        super::resources::worktree::allocate(tx, project_id, task_id)?;
        Ok(())
    }

    /// Registers the run of a card (or of an epic, by its run key) in one transaction: the work
    /// item, its provider and kept agent, the authorized first message, the saved session it
    /// resumes, and the link to the card. A failure leaves none of them behind, so no work item
    /// is ever left without the card it runs.
    pub fn register_card_run(&self, run: &CardRunRecord<'_>) -> Result<WorkId, RuntimeError> {
        self.write(|tx| {
            let item = Self::create_work_in(tx, &run.work)?;
            super::scheduler::configure_agent_work_in(
                tx,
                item.id,
                run.provider,
                false,
                run.kept_agent,
            )?;
            let contract = self.authorize_direct_execution_in(
                tx,
                item.id,
                run.brief,
                run.authorized_by,
                run.now,
            )?;
            if let Some((provider, native_id)) = run.resume {
                Self::seed_resume_session_in(tx, item.id, contract.id, provider, native_id)?;
            }
            Self::link_board_run_in(tx, item.id, run.work.project_id, run.task_id)?;
            Ok(item.id)
        })
    }

    /// The project and board task a work item was started from, if it was started from one.
    pub fn board_run_of(&self, work_id: WorkId) -> Result<Option<(String, i64)>, RuntimeError> {
        self.read(|conn| {
            use rusqlite::OptionalExtension;
            Ok(conn
                .query_row(
                    "SELECT project_id, task_id FROM board_runs
                     WHERE work_id = ?1 AND task_id IS NOT NULL",
                    [work_id.0],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?)
        })
    }

    /// Records that the provider process of a work item exited. A work item that was not
    /// started from a board task has no row, so this does nothing for it.
    pub fn record_board_run_end(
        &self,
        work_id: WorkId,
        ended_at: i64,
        exit_code: Option<i32>,
        denied_tools: &[String],
    ) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "UPDATE board_runs SET exit_code = ?1, denied_tools = ?2 WHERE work_id = ?3",
                params![exit_code, denied_tools.join("\n"), work_id.0],
            )?;
            super::run_end::stamp_end(tx, work_id, ended_at, super::run_end::EndTime::Latest)?;
            super::resources::worktree::release(
                tx,
                super::resources::worktree::Worktree::After(work_id),
            )?;
            Ok(())
        })
    }

    /// The state of the latest run started from a board task. Queued or running work wins
    /// over an ended run, so the answer is `queued` or `running` whenever a duplicate run
    /// must be refused.
    pub fn board_run_state(
        &self,
        project_id: &str,
        task_id: i64,
    ) -> Result<BoardRunState, RuntimeError> {
        self.board_run_state_of(project_id, &RunOwner::Card(task_id))
    }

    /// [`board_run_state`](Self::board_run_state) for any owner of runs: a card, or the request
    /// whose planning run it is.
    pub fn board_run_state_of(
        &self,
        project_id: &str,
        owner: &RunOwner,
    ) -> Result<BoardRunState, RuntimeError> {
        let (task_id, request_id) = owner.columns();
        self.read(|conn| {
            let mut statement = conn.prepare(
                "SELECT w.id, w.lane, w.phase, b.ended_at, b.exit_code, b.denied_tools,
                        b.stopped_at,
                        EXISTS(SELECT 1 FROM scheduler_dispatches d
                               WHERE d.work_id = w.id AND d.state != 'released')
                 FROM board_runs b JOIN work_items w ON w.id = b.work_id
                 WHERE b.project_id = ?1
                   AND ((?2 IS NOT NULL AND b.task_id = ?2)
                        OR (?3 IS NOT NULL AND b.request_id = ?3))
                 ORDER BY w.id DESC",
            )?;
            let rows = statement
                .query_map(params![project_id, task_id, request_id], |row| {
                    Ok::<RunRow, _>((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                        row.get(7)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut latest_ended = None;
            for (id, lane, phase, ended_at, exit_code, denied, stopped_at, dispatched) in rows {
                let open = lane != "done" && lane != "canceled";
                let active = if open && dispatched {
                    Some("running")
                } else if open && (phase == "ready" || phase == "requested") {
                    Some("queued")
                } else {
                    None
                };
                let run = BoardRunState {
                    state: active.unwrap_or("ended"),
                    work_id: Some(id),
                    ended_at,
                    exit_code,
                    denied_tools: denied
                        .split('\n')
                        .filter(|tool| !tool.is_empty())
                        .map(str::to_owned)
                        .collect(),
                    stopped: stopped_at.is_some(),
                    session: None,
                };
                if active == Some("running") {
                    let session = active_session(conn, None, id)?;
                    return Ok(BoardRunState { session, ..run });
                }
                if active.is_some() {
                    return Ok(run);
                }
                if latest_ended.is_none() && ended_at.is_some() {
                    latest_ended = Some(run);
                }
            }
            Ok(latest_ended.unwrap_or_else(BoardRunState::none))
        })
    }

    /// The session of the active run of a board task, optionally of one phase. A card has at
    /// most one active run, so the answer is unique; more than one is a broken invariant and
    /// is reported instead of guessed.
    pub fn board_run_session(
        &self,
        project_id: &str,
        task_id: i64,
        phase: Option<SessionPhase>,
    ) -> Result<Option<RunSession>, RuntimeError> {
        self.board_run_session_of(project_id, &RunOwner::Card(task_id), phase)
    }

    /// [`board_run_session`](Self::board_run_session) for any owner of runs.
    pub fn board_run_session_of(
        &self,
        project_id: &str,
        owner: &RunOwner,
        phase: Option<SessionPhase>,
    ) -> Result<Option<RunSession>, RuntimeError> {
        let (task_id, request_id) = owner.columns();
        self.read(|conn| {
            let mut statement = conn.prepare(
                "SELECT w.id FROM board_runs b JOIN work_items w ON w.id = b.work_id
                 WHERE b.project_id = ?1
                   AND ((?2 IS NOT NULL AND b.task_id = ?2)
                        OR (?3 IS NOT NULL AND b.request_id = ?3))
                   AND w.lane NOT IN ('done', 'canceled')
                   AND EXISTS(SELECT 1 FROM scheduler_dispatches d
                              WHERE d.work_id = w.id AND d.state != 'released')",
            )?;
            let works = statement
                .query_map(params![project_id, task_id, request_id], |row| {
                    row.get::<_, i64>(0)
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            match works.as_slice() {
                [] => Ok(None),
                [work] => active_session(conn, phase, *work),
                _ => Err(RuntimeError::Conflict(
                    "more than one active run for a card",
                )),
            }
        })
    }
}

/// The session behind the one non-released dispatch of a work item.
fn active_session(
    conn: &rusqlite::Connection,
    phase: Option<SessionPhase>,
    work_id: i64,
) -> Result<Option<RunSession>, RuntimeError> {
    use rusqlite::OptionalExtension;
    Ok(conn
        .query_row(
            "SELECT s.phase, s.native_id, d.pid, d.process_fingerprint, d.state
             FROM scheduler_dispatches d
             JOIN attempts a ON a.id = d.attempt_id
             JOIN sessions s ON s.id = a.session_id
             WHERE d.work_id = ?1 AND d.state != 'released'
               AND (?2 IS NULL OR s.phase = ?2)",
            params![work_id, phase],
            |row| {
                Ok(RunSession {
                    work_id,
                    phase: row.get(0)?,
                    native_id: row.get(1)?,
                    pid: row.get(2)?,
                    fingerprint: row.get(3)?,
                    state: row.get(4)?,
                })
            },
        )
        .optional()?)
}
