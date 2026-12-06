//! The run state a reader gets for a card: derived from the scheduler's database when the board
//! runs the card, the stored value otherwise.

use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, NewTask, ProjectId, RunReason, RunState, StateSource};
use board_core::system::runs::state::view;
use board_core::system::store::RuntimeStore;
use chrono::{TimeZone, Utc};
use rusqlite::Connection;

struct Fixture {
    root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let now = Utc.with_ymd_and_hms(2026, 10, 4, 0, 0, 0).unwrap();
    let project = store.create_project("Alpha", now).unwrap().id;
    store
        .create_task(
            &project,
            NewTask {
                title: "Implement".into(),
                description:
                    "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n"
                        .into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            now,
        )
        .unwrap();
    Fixture {
        root,
        store,
        project,
    }
}

impl Fixture {
    /// The scheduler database next to `shared/`, with one run linked to card 1.
    fn run(&self, phase: &str) -> Connection {
        let path = self.root.path().join("agboard.db");
        RuntimeStore::open(&path).unwrap();
        let conn = Connection::open(&path).unwrap();
        conn.execute(
            "INSERT INTO work_items (project_id, workspace, kind, title, rank, lane, phase)
             VALUES (?1, '/work', 'task', 'Implement', 1, 'todo', ?2)",
            [self.project.as_str(), phase],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO board_runs (work_id, project_id, task_id) VALUES (1, ?1, 1)",
            [self.project.as_str()],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO scheduler_work (work_id, provider) VALUES (1, 'claude_code')",
            [],
        )
        .unwrap();
        conn
    }
}

#[test]
fn a_card_without_a_database_keeps_its_stored_state() {
    let fx = fixture();
    let task = view::task(&fx.store, &fx.project, 1).unwrap();
    assert_eq!(task.agent_status, RunState::Idle);
    assert!(task.run_state.is_none());
}

#[test]
fn a_queued_run_shows_idle_with_its_reason_on_every_read() {
    let fx = fixture();
    fx.run("ready");
    let task = view::task(&fx.store, &fx.project, 1).unwrap();
    let info = task.run_state.unwrap();
    assert_eq!(task.agent_status, RunState::Idle);
    assert_eq!(info.reason, Some(RunReason::Queued));
    assert_eq!(info.source, StateSource::Scheduler);
    assert!(!info.startable);
    let board = view::board(&fx.store, &fx.project).unwrap();
    assert_eq!(
        board.tasks[0].run_state.as_ref().unwrap().reason,
        Some(RunReason::Queued)
    );
}

#[test]
fn a_stopped_run_and_a_usage_limit_show_paused_with_their_times() {
    let fx = fixture();
    let conn = fx.run("ready");
    conn.execute(
        "UPDATE scheduler_work SET waiting_reason = 'rate_limited', retry_at = 4000000000
         WHERE work_id = 1",
        [],
    )
    .unwrap();
    let info = view::task(&fx.store, &fx.project, 1)
        .unwrap()
        .run_state
        .unwrap();
    assert_eq!(info.reason, Some(RunReason::RateLimited));
    assert_eq!(info.retry_at.unwrap().timestamp(), 4_000_000_000);

    conn.execute(
        "UPDATE scheduler_work SET waiting_reason = 'auth_required', retry_at = NULL
         WHERE work_id = 1",
        [],
    )
    .unwrap();
    let task = view::task(&fx.store, &fx.project, 1).unwrap();
    assert_eq!(task.agent_status, RunState::Paused);
    assert_eq!(
        task.run_state.unwrap().reason,
        Some(RunReason::AuthRequired)
    );

    conn.execute(
        "UPDATE scheduler_work SET waiting_reason = NULL WHERE work_id = 1",
        [],
    )
    .unwrap();
    conn.execute(
        "UPDATE board_runs SET stopped_at = 5, ended_at = 5, exit_code = 1 WHERE work_id = 1",
        [],
    )
    .unwrap();
    let info = view::task(&fx.store, &fx.project, 1)
        .unwrap()
        .run_state
        .unwrap();
    assert_eq!(info.reason, Some(RunReason::StoppedByPerson));
    assert!(info.startable);
}
