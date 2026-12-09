//! Reading the scheduler's facts about the latest run of every card, with one query.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::business::store::FileStore;
use crate::domain::{ProjectId, RunFacts};
use crate::error::CliError;

/// A card: its project and number.
pub type CardKey = (String, i64);

/// The scheduler database opened for reading only, or `None` when it does not exist or is not
/// at the schema this build reads. Nothing is created or migrated.
pub fn open_read_only(database: &Path) -> Option<Connection> {
    open_read_only_checked(database).ok().flatten()
}

/// [`open_read_only`] for a caller that must not guess: a database that does not exist is
/// `None` (nothing has run), and one that cannot be opened or is at another schema is an error.
pub fn open_read_only_checked(database: &Path) -> Result<Option<Connection>, CliError> {
    if !database.is_file() {
        return Ok(None);
    }
    // Not SQLITE_OPEN_READ_ONLY: in WAL mode a read-only connection cannot create the `-shm`
    // file, so it fails whenever no other connection holds the database open. Without
    // SQLITE_OPEN_CREATE nothing but the WAL's own files is ever created, and `query_only`
    // refuses every write on this connection.
    let connection = Connection::open_with_flags(
        database,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(database_error)?;
    connection
        .busy_timeout(std::time::Duration::from_secs(1))
        .map_err(database_error)?;
    connection
        .pragma_update(None, "query_only", true)
        .map_err(database_error)?;
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(database_error)?;
    if version != crate::system::store::SCHEMA_VERSION {
        return Err(CliError::DatabaseError {
            reason: format!(
                "The scheduler database is at schema version {version}, which this build does not read."
            ),
        });
    }
    Ok(Some(connection))
}

/// A failed read of the scheduler database: a busy database is `database_busy`.
pub fn database_error(error: rusqlite::Error) -> CliError {
    match error.sqlite_error_code() {
        Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked) => {
            CliError::DatabaseBusy
        }
        _ => CliError::DatabaseError {
            reason: error.to_string(),
        },
    }
}

/// The facts of the newest run of each card, for one project or for all. `agents` is the
/// registry the session limits are read from ([`agent_full`]), which only a run that waits to
/// start needs; without it no run counts as waiting for a slot.
pub fn read_facts(
    connection: &Connection,
    project: Option<&str>,
    agents: Option<&FileStore>,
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
    let mut full: HashMap<(String, String), bool> = HashMap::new();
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
        let agent = match agents {
            Some(agents) if queued => starting_agent(agents, &project_id, agent, Some(task_id)),
            _ => agent,
        };
        if let (true, Some(agent), Some(agents)) = (queued, agent, agents) {
            let key = (project_id.clone(), agent);
            if !full.contains_key(&key) {
                // A registry that cannot be read shows no wait: the scheduler, which reads the
                // same limit, refuses the claim and says why.
                // Every run listed here is a card's or an epic's, which takes an execution slot.
                let limited = agent_full(agents, connection, &key.0, &key.1, SlotKind::Execution)?
                    .is_ok_and(|full| full.is_some());
                full.insert(key.clone(), limited);
            }
            run.slot_wait = full[&key];
        }
        out.insert((project_id, task_id), run);
    }
    Ok(out)
}

/// An epic: its project and ID.
pub type EpicKey = (String, String);

/// The run key of every epic that has run, for one project or for all (see `epic_runs`).
pub fn read_epic_run_keys(
    connection: &Connection,
    project: Option<&str>,
) -> rusqlite::Result<HashMap<EpicKey, i64>> {
    let mut statement = connection.prepare(
        "SELECT project_id, epic_id, run_key FROM epic_runs WHERE ?1 IS NULL OR project_id = ?1",
    )?;
    let rows = statement.query_map([project], |row| {
        Ok(((row.get(0)?, row.get(1)?), row.get(2)?))
    })?;
    rows.collect()
}

/// The run a card's state follows: its own latest run, or, for an AI card of an epic that is in
/// Doing, the epic's run when that one is newer. An epic's run works on the cards it has taken up,
/// which are the ones in Doing; the cards it has not reached yet stay in Todo and keep their own
/// state. The card stores none of this: the lane and the run are the facts.
pub fn run_of_card<'a>(
    facts: &'a HashMap<CardKey, RunFacts>,
    epics: &HashMap<EpicKey, i64>,
    project: &str,
    task: &crate::business::store::model::TaskView,
) -> Option<&'a RunFacts> {
    let own = facts.get(&(project.to_owned(), task.id));
    let epic = task
        .epic_id
        .as_deref()
        .filter(|_| {
            task.task_status == crate::domain::Column::Doing
                && task.assignee == crate::domain::Assignee::Ai
        })
        .and_then(|epic| epics.get(&(project.to_owned(), epic.to_owned())))
        .and_then(|key| facts.get(&(project.to_owned(), *key)));
    match (own, epic) {
        (Some(own), Some(epic)) if own.linked_at > epic.linked_at => Some(own),
        (own, epic) => epic.or(own),
    }
}

/// The agent whose session limit is full: its name and its limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentLimit {
    pub name: String,
    pub limit: u32,
}

impl std::fmt::Display for AgentLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Agent {} has reached its limit of {}.",
            self.name, self.limit
        )
    }
}

/// The two kinds of session slot of an agent. The agent's one limit applies to each kind on its
/// own, so with a limit of 3 an agent runs three plans and three runs at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotKind {
    /// The planning run of a request that names no card ("Ask AI" with no card), started or
    /// resumed.
    Plan,
    /// Every other run: a card's run, an epic's run, and the plan that revises a card for a note.
    Execution,
}

impl SlotKind {
    /// The kind of slot the run linked to the request `request` takes (`board_runs.request_id`,
    /// `None` for the run of a card or an epic). The request's own file says whether it names a
    /// card; a request that cannot be read counts as execution, as every run did before plans
    /// had slots of their own.
    pub fn of_run(agents: &FileStore, project: &ProjectId, request: Option<&str>) -> Self {
        match request {
            Some(id) if agents.is_request_without_card(project, id) => Self::Plan,
            _ => Self::Execution,
        }
    }
}

/// Whether the agent `agent` of `project` has every slot of the kind `kind` taken now: the one
/// check of the session limit, which the scheduler makes before it claims a run and the run state
/// makes to say a run waits for a slot. `Ok(Ok(None))` when a slot is free or the registry has no
/// such agent; the inner error is a registry that cannot be read.
pub fn agent_full(
    agents: &FileStore,
    connection: &Connection,
    project: &str,
    agent: &str,
    kind: SlotKind,
) -> rusqlite::Result<Result<Option<AgentLimit>, CliError>> {
    let project_id = match project.parse::<ProjectId>() {
        Ok(id) => id,
        Err(error) => return Ok(Err(error)),
    };
    let (name, limit) = match agents.session_limit(&project_id, agent) {
        Ok(Some(found)) => found,
        Ok(None) => return Ok(Ok(None)),
        Err(error) => return Ok(Err(error)),
    };
    let busy = busy_sessions(agents, connection, &project_id, agent, kind)?;
    let limit = limit.get();
    Ok(Ok(
        (busy >= i64::from(limit)).then_some(AgentLimit { name, limit })
    ))
}

/// The agent a run that has not started yet starts as: the one kept for a run without a card
/// (`stored`), or else the agent of its card (`task_id`) as the card file names it now, so a
/// change of the card's agent while the run waits reaches the run. `None` for a run with
/// neither, and when the card cannot be read. The scheduler claims a run with the same answer.
pub fn starting_agent(
    agents: &FileStore,
    project: &str,
    stored: Option<String>,
    task_id: Option<i64>,
) -> Option<String> {
    if stored.is_some() {
        return stored;
    }
    let task_id = task_id.filter(|id| !crate::system::runs::is_run_key(*id))?;
    let project = project.parse::<ProjectId>().ok()?;
    agents.agent_of_card(&project, task_id).ok().flatten()
}

/// The sessions of an agent that hold a slot of the kind `kind`: a session waiting for an answer
/// holds none.
fn busy_sessions(
    agents: &FileStore,
    connection: &Connection,
    project: &ProjectId,
    agent: &str,
    kind: SlotKind,
) -> rusqlite::Result<i64> {
    let mut statement = connection.prepare(
        "SELECT b.request_id FROM scheduler_dispatches d
         JOIN work_items w ON w.id = d.work_id
         LEFT JOIN board_runs b ON b.work_id = d.work_id
         WHERE d.state != 'released' AND w.project_id = ?1 AND d.agent_id = ?2
            AND d.work_id NOT IN (SELECT work_id FROM scheduler_waiting)",
    )?;
    let requests = statement
        .query_map([project.as_str(), agent], |row| {
            row.get::<_, Option<String>>(0)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let busy = requests
        .iter()
        .filter(|request| SlotKind::of_run(agents, project, request.as_deref()) == kind)
        .count();
    Ok(i64::try_from(busy).unwrap_or(i64::MAX))
}
