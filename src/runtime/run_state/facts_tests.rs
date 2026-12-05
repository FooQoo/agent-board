use std::collections::HashMap;

use rusqlite::Connection;

use std::num::NonZeroU32;

use super::facts::{CardKey, agent_full, open_read_only, read_facts};
use crate::domain::{
    Assignee, CardFacts, Column, Policy, ProjectId, RunFacts, RunReason, RunState, derive_run_state,
};
use crate::file_store::{AgentRoles, FileStore};
use crate::runtime::RuntimeStore;

struct Db {
    _root: tempfile::TempDir,
    path: std::path::PathBuf,
    conn: Connection,
    files: FileStore,
    project: ProjectId,
    /// The ID of the one registered agent.
    agent: String,
}

impl Db {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(crate::brand::DB_FILE);
        RuntimeStore::open(&path).unwrap();
        let conn = Connection::open(&path).unwrap();
        let files = FileStore::open(&root.path().join("shared"));
        let now = crate::clock::now();
        let project = files.create_project("Demo", now).unwrap().id;
        let agent = files
            .register_agent(&project, "Claude", AgentRoles::BOTH, None, now)
            .unwrap()
            .id;
        Self {
            _root: root,
            path,
            conn,
            files,
            project,
            agent,
        }
    }

    fn key(&self, task: i64) -> CardKey {
        (self.project.to_string(), task)
    }

    fn set_limit(&self, limit: u32) {
        self.files
            .update_agent(
                &self.project,
                &self.agent,
                None,
                None,
                None,
                NonZeroU32::new(limit),
            )
            .unwrap();
    }

    /// A card's run: a work item in a lane and phase, linked to the card, with its scheduler row.
    fn run(&self, task: i64, lane: &str, phase: &str, agent: Option<&str>) -> i64 {
        self.conn
            .execute(
                "INSERT INTO work_items (project_id, workspace, kind, title, rank, lane, phase)
                 VALUES (?3, '/work', 'task', 'Card', 1, ?1, ?2)",
                [lane, phase, self.project.as_str()],
            )
            .unwrap();
        let work = self.conn.last_insert_rowid();
        self.conn
            .execute(
                "INSERT INTO board_runs (work_id, project_id, task_id) VALUES (?1, ?3, ?2)",
                rusqlite::params![work, task, self.project.as_str()],
            )
            .unwrap();
        self.conn
            .execute(
                "INSERT INTO scheduler_work (work_id, provider, agent_id)
                 VALUES (?1, 'claude_code', ?2)",
                rusqlite::params![work, agent],
            )
            .unwrap();
        work
    }

    fn dispatch(&self, work: i64, state: &str) {
        self.conn
            .execute(
                "INSERT INTO sessions (work_id, phase, provider)
                 VALUES (?1, 'execution', 'claude_code')",
                [work],
            )
            .unwrap();
        let session = self.conn.last_insert_rowid();
        self.conn
            .execute(
                "INSERT INTO attempts (session_id, epoch, state, owner_token)
                 VALUES (?1, 1, 'running', 't')",
                [session],
            )
            .unwrap();
        let attempt = self.conn.last_insert_rowid();
        self.conn
            .execute(
                "INSERT INTO scheduler_dispatches (attempt_id, work_id, state) VALUES (?1, ?2, ?3)",
                rusqlite::params![attempt, work, state],
            )
            .unwrap();
    }

    /// The facts with the agent's limit as it is.
    fn facts_unchanged(&self) -> HashMap<CardKey, RunFacts> {
        let connection = open_read_only(&self.path).unwrap();
        read_facts(&connection, None, Some(&self.files)).unwrap()
    }

    fn set(&self, sql: &str, work: i64) {
        self.conn.execute(sql, [work]).unwrap();
    }

    fn facts(&self, limit: u32) -> HashMap<CardKey, RunFacts> {
        self.set_limit(limit);
        let connection = open_read_only(&self.path).unwrap();
        read_facts(&connection, None, Some(&self.files)).unwrap()
    }
}

fn card() -> CardFacts {
    CardFacts {
        assignee: Assignee::Ai,
        column: Column::Doing,
        draft: false,
        archived: false,
        awaiting_answer: false,
        acceptance_done: 0,
        acceptance_total: 2,
        stored: RunState::Idle,
        reported_at: None,
        last_activity: None,
    }
}

fn derived(facts: &HashMap<CardKey, RunFacts>, task: i64) -> (RunState, Option<RunReason>) {
    let policy = Policy {
        now: chrono::Utc::now().timestamp(),
        stall_secs: 1_800,
    };
    let run = facts
        .iter()
        .find(|((_, id), _)| *id == task)
        .map(|(_, run)| run)
        .unwrap();
    let out = derive_run_state(&card(), Some(run), &policy);
    (out.state, out.reason)
}

#[test]
fn a_database_that_cannot_be_read_gives_nothing() {
    let root = tempfile::tempdir().unwrap();
    assert!(open_read_only(&root.path().join("missing.db")).is_none());
    let old = root.path().join("old.db");
    Connection::open(&old)
        .unwrap()
        .execute_batch("CREATE TABLE t (a)")
        .unwrap();
    assert!(open_read_only(&old).is_none());
}

#[test]
fn the_newest_run_of_a_card_decides() {
    let db = Db::new();
    let first = db.run(7, "doing", "verifying", None);
    db.set(
        "UPDATE board_runs SET ended_at = 5, exit_code = 0 WHERE work_id = ?1",
        first,
    );
    db.run(7, "doing", "ready", None);
    let facts = db.facts(3);
    assert_eq!(facts.len(), 1);
    assert_eq!(
        derived(&facts, 7),
        (RunState::Idle, Some(RunReason::Queued))
    );
}

#[test]
fn a_full_agent_holds_a_queued_run_back_with_its_reason() {
    let db = Db::new();
    let busy = db.run(1, "doing", "executing", Some(db.agent.as_str()));
    db.dispatch(busy, "running");
    db.run(2, "doing", "ready", Some(db.agent.as_str()));
    let full = db.facts(1);
    assert_eq!(derived(&full, 1), (RunState::Running, None));
    assert_eq!(
        derived(&full, 2),
        (RunState::Idle, Some(RunReason::SlotWait))
    );
    let room = db.facts(2);
    assert_eq!(derived(&room, 2), (RunState::Idle, Some(RunReason::Queued)));
}

#[test]
fn a_reserved_workspace_holds_a_queued_run_back() {
    let db = Db::new();
    let holder = db.run(1, "doing", "executing", None);
    db.dispatch(holder, "running");
    db.set(
        "INSERT INTO scheduler_workspaces (work_id, path, fingerprint) VALUES (?1, '/work', 'f')",
        holder,
    );
    db.run(2, "doing", "ready", None);
    let facts = db.facts(3);
    assert_eq!(
        derived(&facts, 2),
        (RunState::Idle, Some(RunReason::WorkspaceWait))
    );
}

#[test]
fn waits_stops_and_ends_are_read_from_the_rows() {
    let db = Db::new();
    let limited = db.run(1, "doing", "ready", None);
    db.set(
        "UPDATE scheduler_work SET waiting_reason = 'rate_limited', retry_at = 4000000000
         WHERE work_id = ?1",
        limited,
    );
    let signin = db.run(2, "doing", "ready", None);
    db.set(
        "UPDATE scheduler_work SET waiting_reason = 'auth_required' WHERE work_id = ?1",
        signin,
    );
    let stopped = db.run(3, "doing", "verifying", None);
    db.set(
        "UPDATE board_runs SET stopped_at = 9, ended_at = 9, exit_code = 1 WHERE work_id = ?1",
        stopped,
    );
    let ended = db.run(4, "doing", "verifying", None);
    db.set(
        "UPDATE board_runs SET ended_at = 9, exit_code = 0, denied_tools = 'Bash(rm)'
         WHERE work_id = ?1",
        ended,
    );
    let facts = db.facts(3);
    assert_eq!(
        derived(&facts, 1),
        (RunState::Paused, Some(RunReason::RateLimited))
    );
    assert_eq!(facts[&db.key(1)].retry_at, Some(4_000_000_000));
    assert_eq!(
        derived(&facts, 2),
        (RunState::Paused, Some(RunReason::AuthRequired))
    );
    assert_eq!(
        derived(&facts, 3),
        (RunState::Paused, Some(RunReason::StoppedByPerson))
    );
    assert_eq!(
        derived(&facts, 4),
        (RunState::Paused, Some(RunReason::Denied))
    );
    assert_eq!(facts[&db.key(4)].denied_tools, ["Bash(rm)".to_owned()]);
}

#[test]
fn the_times_of_a_run_follow_the_scheduler() {
    let db = Db::new();
    let work = db.run(1, "doing", "executing", None);
    db.dispatch(work, "starting");
    assert!(db.facts(3)[&db.key(1)].started_at.is_none());
    db.set(
        "UPDATE scheduler_dispatches SET state = 'running' WHERE work_id = ?1",
        work,
    );
    let facts = db.facts(3);
    let run = &facts[&db.key(1)];
    assert!(run.started_at.is_some() && run.state_changed_at.is_some());
    db.set(
        "UPDATE scheduler_dispatches SET state = 'released' WHERE work_id = ?1",
        work,
    );
    db.set(
        "UPDATE board_runs SET ended_at = 100, exit_code = 0 WHERE work_id = ?1",
        work,
    );
    let facts = db.facts(3);
    assert!(!facts[&db.key(1)].dispatched);
    assert_eq!(
        derived(&facts, 1),
        (RunState::Paused, Some(RunReason::EndedUnmet))
    );
}

#[test]
fn the_session_limit_is_read_in_one_place_and_an_archived_agent_keeps_it() {
    let db = Db::new();
    let busy = db.run(1, "doing", "executing", Some(db.agent.as_str()));
    db.dispatch(busy, "running");
    db.run(2, "doing", "ready", Some(db.agent.as_str()));
    db.set_limit(1);
    let full = |agent: &str| {
        let connection = open_read_only(&db.path).unwrap();
        agent_full(&db.files, &connection, db.project.as_str(), agent)
            .unwrap()
            .unwrap()
    };
    assert_eq!(full(&db.agent).map(|limit| limit.limit), Some(1));
    // An agent archived while a run of it waits keeps its limit, so the run waits for a slot
    // and then starts: it holds no other run up.
    db.files
        .archive_agent(&db.project, &db.agent, crate::clock::now())
        .unwrap();
    assert_eq!(full(&db.agent).map(|limit| limit.limit), Some(1));
    assert_eq!(
        derived(&db.facts_unchanged(), 2),
        (RunState::Idle, Some(RunReason::SlotWait))
    );
    // An agent the registry does not have sets no limit.
    assert_eq!(full("A-999"), None);
}
