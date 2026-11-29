//! The planning run a request without a target card starts. The run belongs to the request,
//! not to a card: a request has at most one, and the store refuses a second.

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use super::{RapError, RapStore, WorkId};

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

impl RapStore {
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
    ) -> Result<(), RapError> {
        self.write(|tx| {
            let taken: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM board_runs WHERE project_id = ?1 AND request_id = ?2)",
                params![project_id, request_id],
                |row| row.get(0),
            )?;
            if taken {
                return Err(RapError::Conflict("a request that already started a plan"));
            }
            tx.execute(
                "INSERT INTO board_runs (work_id, project_id, request_id, brief, baseline)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![work_id.0, project_id, request_id, brief, baseline],
            )?;
            Ok(())
        })
    }

    /// What a work item was started from, if it was started from the board.
    pub fn board_run_link_of(&self, work_id: WorkId) -> Result<Option<BoardRunLink>, RapError> {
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
    pub fn request_plan_brief(&self, work_id: WorkId) -> Result<Option<String>, RapError> {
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
    ) -> Result<Option<RequestPlanRun>, RapError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT work_id, linked_at, ended_at, exit_code, baseline, implement,
                            follow_up, follow_up_task FROM board_runs
                     WHERE project_id = ?1 AND request_id = ?2",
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
