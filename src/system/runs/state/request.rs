//! The run state of a request's planning run, from the same facts and the same rule as a card's.
//! A request has no acceptance conditions and no lane, so the card it stands in for is an AI card
//! in Doing with none.

use rusqlite::OptionalExtension;

use super::derive;
use crate::domain::{Assignee, CardFacts, Column, RunFacts, RunState, RunStateInfo};
use crate::system::{store::RuntimeError, store::RuntimeStore};

/// The derived state of the latest planning run of `request_id`; `None` when it has none.
pub fn request_run_state(
    store: &RuntimeStore,
    project_id: &str,
    request_id: &str,
    now: i64,
) -> Result<Option<RunStateInfo>, RuntimeError> {
    let facts = store.read(|conn| {
        Ok(conn
            .query_row(
                "SELECT w.lane, w.phase, sw.waiting_reason, sw.retry_at, b.stopped_at,
                        b.ended_at, b.exit_code, b.denied_tools, b.linked_at, b.started_at,
                        b.state_changed_at,
                        EXISTS(SELECT 1 FROM scheduler_dispatches d
                               WHERE d.work_id = w.id AND d.state != 'released'),
                        (SELECT r.path FROM scheduler_workspaces r WHERE r.work_id = w.id)
                 FROM board_runs b
                 JOIN work_items w ON w.id = b.work_id
                 LEFT JOIN scheduler_work sw ON sw.work_id = w.id
                 WHERE b.project_id = ?1 AND b.request_id = ?2
                 ORDER BY b.work_id DESC LIMIT 1",
                rusqlite::params![project_id, request_id],
                |row| {
                    let lane: String = row.get(0)?;
                    let phase: String = row.get(1)?;
                    let denied: String = row.get(7)?;
                    Ok(RunFacts {
                        open: lane != "done" && lane != "canceled",
                        ready: phase == "ready" || phase == "requested",
                        dispatched: row.get(11)?,
                        waiting_reason: row.get(2)?,
                        retry_at: row.get(3)?,
                        stopped_at: row.get(4)?,
                        ended_at: row.get(5)?,
                        exit_code: row.get(6)?,
                        denied_tools: denied
                            .split('\n')
                            .filter(|tool| !tool.is_empty())
                            .map(str::to_owned)
                            .collect(),
                        linked_at: row.get(8)?,
                        started_at: row.get(9)?,
                        state_changed_at: row.get(10)?,
                        slot_wait: false,
                        workspace_wait: false,
                        workspace_path: row.get(12)?,
                    })
                },
            )
            .optional()?)
    })?;
    let card = CardFacts {
        assignee: Assignee::Ai,
        column: Column::Doing,
        draft: false,
        archived: false,
        awaiting_answer: false,
        acceptance_done: 0,
        acceptance_total: 0,
        stored: RunState::Idle,
        reported_at: None,
        last_activity: None,
    };
    Ok(facts.map(|run| derive(&card, Some(&run), now)))
}
