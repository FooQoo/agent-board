//! When the board launches the session of a card, a Todo card moves to Doing with one history
//! line, and its run state is not written. A card that cannot take that change keeps its state.

use board_core::business::store::{Connected, FileStore};
use board_core::domain::{
    Actor, Assignee, ChangeContext, Column, Draft, NewTask, ProjectId, RunState,
};
use chrono::{DateTime, TimeZone, Utc};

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
            board_core::business::store::AgentRoles::NONE,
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
            .assign_task_agent(
                &self.project,
                id,
                Some("A-1"),
                &board_core::system::runs::state::overlay_tasks,
                t0(),
            )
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
fn a_todo_card_moves_to_doing_with_one_history_line_and_its_state_is_not_written() {
    let fx = fx();
    let id = fx.task_in(Column::Todo);
    let before = fx.history_len(id);
    let connected = fx.open();
    assert!(fx.start(id, &connected));
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.task_status, Column::Doing);
    // The card file keeps its stored state: the board derives the state from the run.
    assert_eq!(task.agent_status, RunState::Idle);
    assert_eq!(task.run_connection_id, None);
    assert_eq!(task.history.len(), before + 1);
    assert_eq!(started_lines(&fx, id), 1);

    // The agent's own `mv doing` is no change and adds no history.
    let moved = fx
        .store
        .move_work_task(&fx.project, id, Column::Doing, ctx(Actor::Ai), t0())
        .unwrap();
    assert!(!moved.changed);
    assert_eq!(fx.history_len(id), before + 1);
    // A second start changes nothing: the card is in Doing.
    assert!(!fx.start(id, &connected));

    // The end of the run writes nothing to the card.
    fx.store
        .revoke_board_connection(&fx.project, &connected.connection.id, t0())
        .unwrap();
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.task_status, Column::Doing);
    assert_eq!(task.agent_status, RunState::Idle);
    assert_eq!(task.history.len(), before + 1);
}

#[test]
fn a_card_in_doing_is_left_as_it_is_when_the_board_starts_it_again() {
    let fx = fx();
    let id = fx.task_in(Column::Doing);
    let before = fx.history_len(id);
    let first = fx.open();
    assert!(!fx.start(id, &first));
    fx.store
        .revoke_board_connection(&fx.project, &first.connection.id, t0())
        .unwrap();
    let second = fx.open();
    assert!(!fx.start(id, &second));
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.task_status, Column::Doing);
    assert_eq!(task.agent_status, RunState::Idle);
    assert_eq!(fx.history_len(id), before);
    assert_eq!(started_lines(&fx, id), 0);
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
