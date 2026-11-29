use rusqlite::params;
use serde::Serialize;

use super::{RapError, RapStore, WorkId};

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
}

impl BoardRunState {
    fn none() -> Self {
        Self {
            state: "none",
            work_id: None,
            ended_at: None,
            exit_code: None,
            denied_tools: Vec::new(),
        }
    }
}

type RunRow = (i64, String, String, Option<i64>, Option<i64>, String, bool);

impl RapStore {
    /// Links a work item to the board task it was started from.
    pub fn link_board_run(
        &self,
        work_id: WorkId,
        project_id: &str,
        task_id: i64,
    ) -> Result<(), RapError> {
        self.write(|tx| {
            tx.execute(
                "INSERT INTO board_runs (work_id, project_id, task_id) VALUES (?1, ?2, ?3)",
                params![work_id.0, project_id, task_id],
            )?;
            Ok(())
        })
    }

    /// The project and board task a work item was started from, if it was started from one.
    pub fn board_run_of(&self, work_id: WorkId) -> Result<Option<(String, i64)>, RapError> {
        self.read(|conn| {
            use rusqlite::OptionalExtension;
            Ok(conn
                .query_row(
                    "SELECT project_id, task_id FROM board_runs WHERE work_id = ?1",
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
    ) -> Result<(), RapError> {
        self.write(|tx| {
            tx.execute(
                "UPDATE board_runs SET ended_at = ?1, exit_code = ?2, denied_tools = ?3
                 WHERE work_id = ?4",
                params![ended_at, exit_code, denied_tools.join("\n"), work_id.0],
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
    ) -> Result<BoardRunState, RapError> {
        self.read(|conn| {
            let mut statement = conn.prepare(
                "SELECT w.id, w.lane, w.phase, b.ended_at, b.exit_code, b.denied_tools,
                        EXISTS(SELECT 1 FROM scheduler_dispatches d
                               WHERE d.work_id = w.id AND d.state != 'released')
                 FROM board_runs b JOIN work_items w ON w.id = b.work_id
                 WHERE b.project_id = ?1 AND b.task_id = ?2
                 ORDER BY w.id DESC",
            )?;
            let rows = statement
                .query_map(params![project_id, task_id], |row| {
                    Ok::<RunRow, _>((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut latest_ended = None;
            for (id, lane, phase, ended_at, exit_code, denied, dispatched) in rows {
                let open = lane != "done" && lane != "canceled";
                let active = if open && dispatched {
                    Some("running")
                } else if open && phase == "ready" {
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
                };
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
}
