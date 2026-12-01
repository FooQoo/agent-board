//! Reading the scheduler's facts about the latest run of every card, with one query.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{Connection, OpenFlags};

use crate::domain::RunFacts;

/// A card: its project and number.
pub type CardKey = (String, i64);

/// The scheduler database opened for reading only, or `None` when it does not exist or is not
/// at the schema this build reads. Nothing is created or migrated.
pub fn open_read_only(database: &Path) -> Option<Connection> {
    if !database.is_file() {
        return None;
    }
    let connection = Connection::open_with_flags(
        database,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    connection
        .busy_timeout(std::time::Duration::from_secs(1))
        .ok()?;
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .ok()?;
    (usize::try_from(version).ok()? == super::super::MIGRATIONS.len()).then_some(connection)
}

/// The facts of the newest run of each card, for one project or for all. `session_limit` gives
/// the session limit of an agent (`project`, `agent`), which only a run that waits to start needs.
pub fn read_facts(
    connection: &Connection,
    project: Option<&str>,
    session_limit: &dyn Fn(&str, &str) -> Option<u32>,
) -> rusqlite::Result<HashMap<CardKey, RunFacts>> {
    let mut statement = connection.prepare(
        "SELECT b.project_id, b.task_id, w.lane, w.phase, w.id, w.workspace, sw.agent_id,
                sw.waiting_reason, sw.retry_at, b.stopped_at, b.ended_at, b.exit_code,
                b.denied_tools, b.linked_at, b.started_at, b.state_changed_at,
                EXISTS(SELECT 1 FROM scheduler_dispatches d
                       WHERE d.work_id = w.id AND d.state != 'released'),
                EXISTS(SELECT 1 FROM scheduler_workspaces r
                       WHERE r.path = w.workspace AND r.work_id <> w.id
                         AND (SELECT s.phase FROM sessions s WHERE s.work_id = r.work_id
                              ORDER BY s.id DESC LIMIT 1) IS NOT 'planning'),
                (SELECT r.path FROM scheduler_workspaces r WHERE r.work_id = w.id)
         FROM board_runs b
         JOIN work_items w ON w.id = b.work_id
         LEFT JOIN scheduler_work sw ON sw.work_id = w.id
         WHERE b.task_id IS NOT NULL AND (?1 IS NULL OR b.project_id = ?1)
           AND b.work_id = (SELECT MAX(b2.work_id) FROM board_runs b2
                            WHERE b2.project_id = b.project_id AND b2.task_id = b.task_id)",
    )?;
    let mut rows = statement.query([project])?;
    let mut out = HashMap::new();
    let mut busy: HashMap<(String, String), i64> = HashMap::new();
    while let Some(row) = rows.next()? {
        let (project_id, task_id): (String, i64) = (row.get(0)?, row.get(1)?);
        let lane: String = row.get(2)?;
        let phase: String = row.get(3)?;
        let agent: Option<String> = row.get(6)?;
        let denied: String = row.get(12)?;
        let mut run = RunFacts {
            open: lane != "done" && lane != "canceled",
            ready: phase == "ready",
            dispatched: row.get(16)?,
            waiting_reason: row.get(7)?,
            retry_at: row.get(8)?,
            stopped_at: row.get(9)?,
            ended_at: row.get(10)?,
            exit_code: row.get(11)?,
            denied_tools: denied
                .split('\n')
                .filter(|tool| !tool.is_empty())
                .map(str::to_owned)
                .collect(),
            linked_at: row.get(13)?,
            started_at: row.get(14)?,
            state_changed_at: row.get(15)?,
            slot_wait: false,
            workspace_wait: row.get(17)?,
            workspace_path: row.get(18)?,
        };
        let queued = run.open
            && run.ready
            && !run.dispatched
            && run.waiting_reason.is_none()
            && run.stopped_at.is_none()
            && run.ended_at.is_none();
        if let (true, Some(agent)) = (queued, agent)
            && let Some(limit) = session_limit(&project_id, &agent)
        {
            let key = (project_id.clone(), agent.clone());
            if !busy.contains_key(&key) {
                let count = busy_sessions(connection, &project_id, &agent)?;
                busy.insert(key.clone(), count);
            }
            run.slot_wait = busy[&key] >= i64::from(limit);
        }
        out.insert((project_id, task_id), run);
    }
    Ok(out)
}

/// The sessions of an agent that hold a slot: a session waiting for an answer holds none.
fn busy_sessions(connection: &Connection, project: &str, agent: &str) -> rusqlite::Result<i64> {
    connection.query_row(
        "SELECT COUNT(*) FROM scheduler_dispatches d
         JOIN scheduler_work sw ON sw.work_id = d.work_id
         JOIN work_items w ON w.id = d.work_id
         WHERE d.state != 'released' AND w.project_id = ?1 AND sw.agent_id = ?2
            AND d.work_id NOT IN (SELECT work_id FROM scheduler_waiting)",
        [project, agent],
        |row| row.get(0),
    )
}
