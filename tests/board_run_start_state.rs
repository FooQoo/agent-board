//! When the board launches the session of a card, the card moves to Doing and runs on the
//! connection the board opened for it, with one history line. A card that cannot take that
//! change keeps its state.

use chrono::{DateTime, TimeZone, Utc};
use remote_agent_project::domain::{
    Actor, Assignee, ChangeContext, Column, Draft, NewTask, ProjectId, RunState,
};
use remote_agent_project::file_store::{Connected, FileStore};

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 30, 9, 0, 0).unwrap()
}

fn ctx(actor: Actor) -> ChangeContext {
    ChangeContext {
        actor,
        reason: String::new(),
    }
}

struct Fx {
    _root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Alpha", t0()).unwrap().id;
    store
        .register_agent(
            &project,
            "Coder",
            remote_agent_project::file_store::AgentRoles::NONE,
            Some("claude-code"),
            t0(),
        )
        .unwrap();
    Fx {
        _root: root,
        store,
        project,
    }
}

impl Fx {
    fn task_in(&self, lane: Column) -> i64 {
        let id = self
            .store
            .create_task(
                &self.project,
                NewTask {
                    title: "work".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                t0(),
            )
            .unwrap()
            .id;
        self.store
            .assign_task_agent(&self.project, id, Some("A-1"), t0())
            .unwrap();
        self.store
            .move_work_task_for_user(&self.project, id, lane, ctx(Actor::Human), t0())
            .unwrap();
        id
    }

    fn open(&self) -> Connected {
        self.store
            .open_board_connection(&self.project, "A-1", "claude-code", "board run", t0())
            .unwrap()
    }

    fn start(&self, id: i64, connected: &Connected) -> bool {
        self.store
            .mark_board_run_started(&self.project, id, &connected.connection.id, t0())
            .unwrap()
    }

    fn history_len(&self, id: i64) -> usize {
        self.store.task(&self.project, id).unwrap().history.len()
    }
}

fn started_lines(fx: &Fx, id: i64) -> usize {
    fx.store
        .task(&fx.project, id)
        .unwrap()
        .history
        .iter()
        .filter(|e| {
            let line = format!("{e:?}");
            line.contains("The board started the agent")
                || line.contains("ボードがエージェントを起動した")
        })
        .count()
}

#[test]
fn a_todo_card_moves_to_doing_and_runs_on_the_board_connection_with_one_history_line() {
    let fx = fx();
    let id = fx.task_in(Column::Todo);
    let before = fx.history_len(id);
    let connected = fx.open();
    assert!(fx.start(id, &connected));
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.task_status, Column::Doing);
    assert_eq!(task.agent_status, RunState::Running);
    assert_eq!(
        task.run_connection_id.as_deref(),
        Some(connected.connection.id.as_str())
    );
    assert_eq!(task.history.len(), before + 1);
    assert_eq!(started_lines(&fx, id), 1);

    // The agent's own `mv doing` and `state running` are no change and add no history.
    let moved = fx
        .store
        .move_work_task(&fx.project, id, Column::Doing, ctx(Actor::Ai), t0())
        .unwrap();
    assert!(!moved.changed);
    let ran = fx
        .store
        .set_agent_status_connected(
            &fx.project,
            id,
            RunState::Running,
            ctx(Actor::Ai),
            &connected.secret,
            t0(),
        )
        .unwrap();
    assert!(!ran.changed);
    assert_eq!(fx.history_len(id), before + 1);
    // A second start on the same connection changes nothing.
    assert!(!fx.start(id, &connected));

    // The run ends: the card waits and stays in Doing.
    fx.store
        .revoke_board_connection(&fx.project, &connected.connection.id, t0())
        .unwrap();
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.task_status, Column::Doing);
    assert_eq!(task.agent_status, RunState::Paused);
    assert_eq!(task.run_connection_id, None);
}

#[test]
fn a_waiting_card_in_doing_runs_again_when_the_board_starts_it() {
    let fx = fx();
    let id = fx.task_in(Column::Doing);
    // Idle in Doing runs.
    let first = fx.open();
    assert!(fx.start(id, &first));
    // Paused in Doing runs again on the next connection.
    fx.store
        .revoke_board_connection(&fx.project, &first.connection.id, t0())
        .unwrap();
    assert_eq!(
        fx.store.task(&fx.project, id).unwrap().agent_status,
        RunState::Paused
    );
    let second = fx.open();
    assert!(fx.start(id, &second));
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.task_status, Column::Doing);
    assert_eq!(task.agent_status, RunState::Running);
    assert_eq!(
        task.run_connection_id.as_deref(),
        Some(second.connection.id.as_str())
    );
    assert_eq!(started_lines(&fx, id), 2);
}

#[test]
fn a_card_that_cannot_run_keeps_its_state() {
    let fx = fx();
    let connected = fx.open();

    let backlog = fx.task_in(Column::Backlog);
    let draft = fx.task_in(Column::Todo);
    fx.store
        .set_draft(&fx.project, draft, Some(Draft::Human), false, t0())
        .unwrap();
    let archived = fx.task_in(Column::Todo);
    fx.store.archive_task(&fx.project, archived, t0()).unwrap();
    let done = fx.task_in(Column::Done);

    for id in [backlog, draft, archived, done] {
        let before = fx.store.task(&fx.project, id).unwrap();
        assert!(!fx.start(id, &connected), "card {id} changed");
        let after = fx.store.task(&fx.project, id).unwrap();
        assert_eq!(after.task_status, before.task_status);
        assert_eq!(after.agent_status, before.agent_status);
        assert_eq!(after.history.len(), before.history.len());
    }
}

#[test]
fn a_replaced_connection_does_not_start_the_card() {
    let fx = fx();
    let id = fx.task_in(Column::Todo);
    let old = fx.open();
    // Another session of the same agent replaced the connection before the card was marked.
    let _new = fx.open();
    assert!(!fx.start(id, &old));
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.task_status, Column::Todo);
    assert_eq!(task.agent_status, RunState::Idle);
}
