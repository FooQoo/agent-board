//! The cards of an epic's run: the board moves the first card the run takes up to Doing when it
//! launches the session, the session moves each later card itself, and a card in Doing shows the
//! state of the epic's run, derived and never written to the card. The cards the run has not
//! reached stay in Todo and idle.

use board_core::business::store::model::NewEpic;
use board_core::business::store::validate::EpicId;
use board_core::business::store::{Connected, FileStore, RunScope};
use board_core::domain::{
    Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunReason, RunState, StateSource,
};
use board_core::system::runs::state::view;
use board_core::system::store::RuntimeStore;
use chrono::{DateTime, TimeZone, Utc};
use rusqlite::Connection;

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 2, 9, 0, 0).unwrap()
}

fn ai() -> ChangeContext {
    ChangeContext {
        actor: Actor::Ai,
        reason: String::new(),
    }
}

struct Fx {
    root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
    cards: Vec<i64>,
    conn: Connection,
    key: i64,
}

/// An epic with three AI cards in Todo, given to the first agent, and the scheduler database
/// next to `shared/` with the epic's run key.
fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Alpha", t0()).unwrap().id;
    store
        .create_epic(
            &project,
            NewEpic {
                id: "SHIP".into(),
                name: "Ship".into(),
                color: None,
                draft: None,
                document: None,
            },
            t0(),
        )
        .unwrap();
    let epic = EpicId::normalize("SHIP").unwrap();
    let cards: Vec<i64> = ["first", "second", "third"]
        .iter()
        .map(|title| {
            let id = store
                .create_task(
                    &project,
                    NewTask {
                        title: (*title).into(),
                        description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n".into(),
                        assignee: Assignee::Ai,
                        actor: Actor::Human,
                        draft: None,
                    },
                    t0(),
                )
                .unwrap()
                .id;
            store
                .set_task_epic(&project, id, Some(&epic), Actor::Human, t0())
                .unwrap();
            id
        })
        .collect();
    let path = root.path().join("agboard.db");
    let runtime = RuntimeStore::open(&path).unwrap();
    let key = runtime
        .epic_run_key(project.as_str(), "SHIP", t0().timestamp())
        .unwrap();
    let conn = Connection::open(&path).unwrap();
    Fx {
        root,
        store,
        project,
        cards,
        conn,
        key,
    }
}

impl Fx {
    /// A run linked to `task_id` (a card, or the epic's key) that waits to start.
    fn queue(&self, task_id: i64, linked_at: i64) -> i64 {
        self.conn
            .execute(
                "INSERT INTO work_items (project_id, workspace, kind, title, rank, lane, phase)
                 VALUES (?1, '/work', 'task', 'Run', 1, 'todo', 'ready')",
                [self.project.as_str()],
            )
            .unwrap();
        let work = self.conn.last_insert_rowid();
        self.conn
            .execute(
                "INSERT INTO board_runs (work_id, project_id, task_id, linked_at)
                 VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![work, self.project.as_str(), task_id, linked_at],
            )
            .unwrap();
        self.conn
            .execute(
                "INSERT INTO scheduler_work (work_id, provider, agent_id)
                 VALUES (?1, 'claude_code', 'A-1')",
                [work],
            )
            .unwrap();
        work
    }

    /// The run's session holds a slot: its process lives.
    fn launch(&self, work: i64) {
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
                "INSERT INTO scheduler_dispatches (attempt_id, work_id, state)
                 VALUES (?1, ?2, 'running')",
                rusqlite::params![attempt, work],
            )
            .unwrap();
    }

    /// The board opens the epic's connection and marks the run started, as `BoardSessions` does.
    fn open(&self) -> (Connected, Option<i64>) {
        let connected = self
            .store
            .open_board_run_connection(
                &self.project,
                "A-1",
                "claude-code",
                "board run",
                RunScope::Card { task_id: self.key },
                None,
                t0(),
            )
            .unwrap();
        let moved = self
            .store
            .mark_epic_run_started(&self.project, "SHIP", &connected.connection.id, t0())
            .unwrap();
        (connected, moved)
    }

    fn card(&self, index: usize) -> board_core::business::store::model::TaskView {
        view::task(&self.store, &self.project, self.cards[index]).unwrap()
    }

    fn lane_lines(&self, index: usize) -> usize {
        self.card(index)
            .history
            .iter()
            .filter(|entry| format!("{entry:?}").contains("Doing"))
            .count()
    }

    fn stored_state(&self, index: usize) -> String {
        let file = self
            .root
            .path()
            .join("shared/projects")
            .join(self.project.as_str())
            .join(format!("tasks/{}/task.json", self.cards[index]));
        let json: serde_json::Value =
            serde_json::from_str(&task_record::read_to_string(file).unwrap()).unwrap();
        json["agentStatus"].as_str().unwrap().to_owned()
    }

    fn board_state(&self, index: usize) -> (Column, RunState) {
        let board = view::board(&self.store, &self.project).unwrap();
        let task = board
            .tasks
            .iter()
            .find(|task| task.id == self.cards[index])
            .unwrap();
        (task.task_status, task.agent_status)
    }
}

#[test]
fn a_queued_epic_run_leaves_every_card_in_todo_and_idle() {
    let fx = fx();
    fx.queue(fx.key, t0().timestamp());
    for index in 0..3 {
        let card = fx.card(index);
        assert_eq!(card.task_status, Column::Todo);
        assert_eq!(card.agent_status, RunState::Idle);
        assert!(card.run_state.is_none());
    }
}

#[test]
fn the_first_card_runs_when_the_session_starts_and_a_later_one_when_the_session_takes_it_up() {
    let fx = fx();
    let work = fx.queue(fx.key, t0().timestamp());
    fx.launch(work);
    let (_connected, moved) = fx.open();
    assert_eq!(moved, Some(fx.cards[0]));

    // The first card is in Doing and running on every read; the card file keeps idle.
    let first = fx.card(0);
    assert_eq!(first.task_status, Column::Doing);
    assert_eq!(first.agent_status, RunState::Running);
    assert_eq!(first.run_state.unwrap().source, StateSource::Scheduler);
    assert_eq!(fx.board_state(0), (Column::Doing, RunState::Running));
    assert_eq!(fx.stored_state(0), "idle");
    assert_eq!(fx.lane_lines(0), 1);
    // The session's own `mv doing` of that card is no change and adds no history.
    let again = fx
        .store
        .move_work_task(&fx.project, fx.cards[0], Column::Doing, ai(), t0())
        .unwrap();
    assert!(!again.changed);
    assert_eq!(fx.lane_lines(0), 1);

    // The cards not reached yet stay in Todo and idle.
    for index in 1..3 {
        assert_eq!(fx.board_state(index), (Column::Todo, RunState::Idle));
        assert!(fx.card(index).run_state.is_none());
    }

    // The session takes up the second card.
    fx.store
        .move_work_task(&fx.project, fx.cards[1], Column::Doing, ai(), t0())
        .unwrap();
    assert_eq!(fx.board_state(1), (Column::Doing, RunState::Running));
    assert_eq!(fx.stored_state(1), "idle");
    assert_eq!(fx.lane_lines(1), 1);
    assert_eq!(fx.board_state(2), (Column::Todo, RunState::Idle));

    // A session the board starts again goes on with the cards in Doing and moves none.
    let (_second, moved) = fx.open();
    assert_eq!(moved, None);
    assert_eq!(fx.board_state(2), (Column::Todo, RunState::Idle));
}

#[test]
fn a_stopped_or_ended_epic_run_leaves_its_cards_in_doing_and_no_longer_running() {
    let fx = fx();
    let work = fx.queue(fx.key, t0().timestamp());
    fx.launch(work);
    fx.open();
    fx.store
        .move_work_task(&fx.project, fx.cards[1], Column::Doing, ai(), t0())
        .unwrap();

    // A person stops the run.
    fx.conn
        .execute(
            "UPDATE scheduler_dispatches SET state = 'released' WHERE work_id = ?1",
            [work],
        )
        .unwrap();
    fx.conn
        .execute(
            "UPDATE board_runs SET stopped_at = 5, ended_at = 5, exit_code = 1 WHERE work_id = ?1",
            [work],
        )
        .unwrap();
    for index in 0..2 {
        let card = fx.card(index);
        assert_eq!(card.task_status, Column::Doing);
        assert_eq!(card.agent_status, RunState::Paused);
        assert_eq!(
            card.run_state.unwrap().reason,
            Some(RunReason::StoppedByPerson)
        );
    }
    assert_eq!(fx.board_state(2), (Column::Todo, RunState::Idle));

    // A run that ended by itself is not running either.
    fx.conn
        .execute(
            "UPDATE board_runs SET stopped_at = NULL, exit_code = 0 WHERE work_id = ?1",
            [work],
        )
        .unwrap();
    for index in 0..2 {
        let (lane, state) = fx.board_state(index);
        assert_eq!(lane, Column::Doing);
        assert_ne!(state, RunState::Running);
    }
}

#[test]
fn the_board_manages_an_epic_card_only_while_the_epic_run_is_open() {
    let fx = fx();
    let shared = fx.root.path().join("shared");
    let managed = |index: usize| {
        board_core::system::runs::state::is_board_managed(&shared, &fx.project, fx.cards[index])
    };
    assert_eq!(managed(0), Ok(false));
    let work = fx.queue(fx.key, t0().timestamp());
    assert_eq!(managed(0), Ok(true));
    assert_eq!(managed(2), Ok(true));
    fx.conn
        .execute(
            "UPDATE work_items SET lane = 'done', phase = 'completed' WHERE id = ?1",
            [work],
        )
        .unwrap();
    assert_eq!(managed(0), Ok(false));
}

#[test]
fn a_report_after_the_epic_run_ended_shows_on_the_card() {
    let fx = fx();
    let work = fx.queue(fx.key, t0().timestamp());
    fx.launch(work);
    fx.open();
    fx.conn
        .execute(
            "UPDATE scheduler_dispatches SET state = 'released' WHERE work_id = ?1",
            [work],
        )
        .unwrap();
    fx.conn
        .execute(
            "UPDATE board_runs SET ended_at = ?2, exit_code = 0 WHERE work_id = ?1",
            rusqlite::params![work, t0().timestamp() + 10],
        )
        .unwrap();
    fx.conn
        .execute(
            "UPDATE work_items SET lane = 'done', phase = 'completed' WHERE id = ?1",
            [work],
        )
        .unwrap();
    // The run's end decides the state until somebody reports one.
    let card = fx.card(0);
    assert_eq!(card.agent_status, RunState::Paused);
    assert_eq!(card.run_state.unwrap().reason, Some(RunReason::EndedUnmet));

    let human = ChangeContext {
        actor: Actor::Human,
        reason: String::new(),
    };
    // A person takes the card up in a session outside the board. The database stamps the run's
    // changes with the real clock, so the report comes after it.
    fx.store
        .set_agent_status(
            &fx.project,
            fx.cards[0],
            RunState::Running,
            human,
            Utc::now() + chrono::Duration::seconds(60),
        )
        .unwrap();
    let card = fx.card(0);
    assert_eq!(card.agent_status, RunState::Running);
    assert_eq!(card.run_state.unwrap().source, StateSource::Stored);
}

#[test]
fn a_database_that_cannot_be_read_fails_the_board_run_check() {
    let fx = fx();
    fx.conn.pragma_update(None, "user_version", 9_999).unwrap();
    let shared = fx.root.path().join("shared");
    let checked =
        board_core::system::runs::state::is_board_managed(&shared, &fx.project, fx.cards[0]);
    assert!(matches!(
        checked,
        Err(board_core::error::CliError::DatabaseError { .. })
    ));
}

#[test]
fn a_card_run_of_its_own_that_is_newer_than_the_epic_run_decides_its_state() {
    let fx = fx();
    let epic = fx.queue(fx.key, 100);
    fx.launch(epic);
    fx.open();
    // The first card ran on its own after the epic's run was linked; that run only waits.
    fx.queue(fx.cards[0], 200);
    let card = fx.card(0);
    assert_eq!(card.task_status, Column::Doing);
    assert_eq!(card.agent_status, RunState::Idle);
    assert_eq!(card.run_state.unwrap().reason, Some(RunReason::Queued));
    // An older run of its own gives way to the epic's.
    fx.conn
        .execute(
            "UPDATE board_runs SET linked_at = 50 WHERE task_id = ?1",
            [fx.cards[0]],
        )
        .unwrap();
    assert_eq!(fx.card(0).agent_status, RunState::Running);
}

#[path = "support/task_record.rs"]
mod task_record;
