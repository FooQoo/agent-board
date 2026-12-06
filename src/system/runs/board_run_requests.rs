//! The planning run a request without a target card starts. The run belongs to the request,
//! not to a card: a request has at most one, and the store refuses a second.

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::system::{store::RuntimeError, store::RuntimeStore, store::WorkId};

/// What a work item started from the board was started from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardRunLink {
    /// A run of a card ("Run now").
    Task { project_id: String, task_id: i64 },
    /// A planning run of a request that has no target card.
    Request {
        project_id: String,
        request_id: String,
    },
}

/// The planning run of a request, as the request's detail shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestPlanRun {
    pub work_id: i64,
    /// When the run was started (unix seconds).
    pub started_at: i64,
    /// When the provider process exited; `None` while the run is going on.
    pub ended_at: Option<i64>,
    pub exit_code: Option<i64>,
    /// What the board held when the run was linked, as the caller stored it.
    #[serde(skip)]
    pub baseline: String,
    /// The request asked to go on to implementation.
    pub implement: bool,
    /// What followed the planning run when it asked to go on; empty until the board decided.
    pub follow_up: String,
    /// The card the board started after the plan, once it did.
    pub follow_up_task: Option<i64>,
}

/// A planning run that has ended, or whose work item was closed before it could run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndedPlanRun {
    pub work_id: i64,
    pub project_id: String,
    pub request_id: String,
    /// When the provider process exited; `None` when the work item was closed without one.
    pub ended_at: Option<i64>,
    pub exit_code: Option<i64>,
    /// A person stopped the run.
    pub stopped: bool,
}

impl RuntimeStore {
    /// The planning runs linked since `since` (unix seconds) that have ended, or whose work item
    /// was closed (done or canceled) without a run. The caller records each one's outcome on its
    /// request once.
    pub fn ended_plan_runs(&self, since: i64) -> Result<Vec<EndedPlanRun>, RuntimeError> {
        self.read(|conn| {
            let mut statement = conn.prepare(
                "SELECT b.work_id, b.project_id, b.request_id, b.ended_at, b.exit_code,
                        b.stopped_at IS NOT NULL
                 FROM board_runs b JOIN work_items w ON w.id = b.work_id
                 WHERE b.request_id IS NOT NULL AND b.linked_at >= ?1
                   AND (b.ended_at IS NOT NULL OR w.lane IN ('done', 'canceled'))",
            )?;
            let rows = statement
                .query_map([since], |row| {
                    Ok(EndedPlanRun {
                        work_id: row.get(0)?,
                        project_id: row.get(1)?,
                        request_id: row.get(2)?,
                        ended_at: row.get(3)?,
                        exit_code: row.get(4)?,
                        stopped: row.get(5)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    /// Links a work item to the request whose planning run it is, and keeps the first
    /// instruction (`brief`) the session is started with and the `baseline` of what the board
    /// held, which the caller reads back to tell what the run created. A request that already has a run is
    /// `Conflict`: it is started once.
    pub fn link_request_run(
        &self,
        work_id: WorkId,
        project_id: &str,
        request_id: &str,
        brief: &str,
        baseline: &str,
    ) -> Result<(), RuntimeError> {
        self.write(|tx| {
            let taken: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM board_runs WHERE project_id = ?1 AND request_id = ?2)",
                params![project_id, request_id],
                |row| row.get(0),
            )?;
            if taken {
                return Err(RuntimeError::Conflict(
                    "a request that already started a plan",
                ));
            }
            tx.execute(
                "INSERT INTO board_runs (work_id, project_id, request_id, brief, baseline)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![work_id.0, project_id, request_id, brief, baseline],
            )?;
            Ok(())
        })
    }

    /// Links a work item to the request whose planning it continues: a run that resumes the
    /// planning session, or starts a new one with the earlier runs' log. It keeps what the board
    /// held when the first run was linked, so what the plan made counts across the runs, and the
    /// request's wish to go on to implementation. `brief` is the new run's first instruction.
    pub fn link_request_rerun(
        &self,
        work_id: WorkId,
        project_id: &str,
        request_id: &str,
        brief: &str,
    ) -> Result<(), RuntimeError> {
        self.write(|tx| {
            let first: Option<(String, i64)> = tx
                .query_row(
                    "SELECT baseline, implement FROM board_runs
                     WHERE project_id = ?1 AND request_id = ?2 ORDER BY work_id LIMIT 1",
                    params![project_id, request_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let (baseline, implement) = first.ok_or(RuntimeError::NotFound("planning run"))?;
            tx.execute(
                "INSERT INTO board_runs (work_id, project_id, request_id, brief, baseline, implement)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![work_id.0, project_id, request_id, brief, baseline, implement],
            )?;
            Ok(())
        })
    }

    /// What a work item was started from, if it was started from the board.
    pub fn board_run_link_of(&self, work_id: WorkId) -> Result<Option<BoardRunLink>, RuntimeError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT project_id, task_id, request_id FROM board_runs WHERE work_id = ?1",
                    [work_id.0],
                    |row| {
                        let project_id: String = row.get(0)?;
                        let task_id: Option<i64> = row.get(1)?;
                        let request_id: Option<String> = row.get(2)?;
                        Ok(match (task_id, request_id) {
                            (Some(task_id), _) => BoardRunLink::Task {
                                project_id,
                                task_id,
                            },
                            (None, request_id) => BoardRunLink::Request {
                                project_id,
                                request_id: request_id.unwrap_or_default(),
                            },
                        })
                    },
                )
                .optional()?)
        })
    }

    /// The first instruction of the planning run of a work item; `None` when the work item is
    /// not the planning run of a request.
    pub fn request_plan_brief(&self, work_id: WorkId) -> Result<Option<String>, RuntimeError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT brief FROM board_runs WHERE work_id = ?1 AND request_id IS NOT NULL",
                    [work_id.0],
                    |row| row.get(0),
                )
                .optional()?)
        })
    }

    /// The planning run of a request, or `None` when it has not started one.
    pub fn request_plan_run(
        &self,
        project_id: &str,
        request_id: &str,
    ) -> Result<Option<RequestPlanRun>, RuntimeError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT work_id, linked_at, ended_at, exit_code, baseline, implement,
                            follow_up, follow_up_task FROM board_runs
                     WHERE project_id = ?1 AND request_id = ?2
                     ORDER BY work_id DESC LIMIT 1",
                    params![project_id, request_id],
                    |row| {
                        Ok(RequestPlanRun {
                            work_id: row.get(0)?,
                            started_at: row.get(1)?,
                            ended_at: row.get(2)?,
                            exit_code: row.get(3)?,
                            baseline: row.get(4)?,
                            implement: row.get::<_, i64>(5)? != 0,
                            follow_up: row.get(6)?,
                            follow_up_task: row.get(7)?,
                        })
                    },
                )
                .optional()?)
        })
    }
}
