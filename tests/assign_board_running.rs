//! A change of a card's agent, and the deletion of an agent, judge whether a card runs by the
//! state the board shows. A card the board runs never stores Running, so its derived state is
//! read: while the board runs it and shows Running, its agent stays. A card the board does not
//! run is judged by its stored state, as before.

use board_core::business::store::model::NewEpic;
use board_core::business::store::validate::EpicId;
use board_core::business::store::{AgentRoles, EpicAssignState, FileStore};
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState};
use board_core::error::CliError;
use board_core::system::runs::state::{overlay_tasks, view};
use board_core::system::store::RuntimeStore;
use chrono::{DateTime, TimeZone, Utc};
use rusqlite::Connection;

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 7, 9, 0, 0).unwrap()
}

fn human() -> ChangeContext {
    ChangeContext {
        actor: Actor::Human,
        reason: String::new(),
    }
}

struct Fx {
    _root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
    conn: Connection,
    /// The default agent, then a second one.
    a: String,
    b: String,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Alpha", t0()).unwrap().id;
    let path = root.path().join("agboard.db");
    RuntimeStore::open(&path).unwrap();
    let conn = Connection::open(&path).unwrap();
    let mut fx = Fx {
        _root: root,
        store,
        project,
        conn,
        a: String::new(),
        b: String::new(),
    };
    // The first AI task creates the default agent.
    fx.task(Column::Todo);
    fx.a = fx.store.list_agents(&fx.project).unwrap()[0].id.clone();
    fx.b = fx
        .store
        .register_agent(&fx.project, "Other", AgentRoles::NONE, None, t0())
        .unwrap()
        .id;
    fx
}

impl Fx {
    fn task(&self, lane: Column) -> i64 {
        let id = self
            .store
            .create_task(
                &self.project,
                NewTask {
                    title: "work".into(),
                    description:
                        "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n"
                            .into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                t0(),
            )
            .unwrap()
            .id;
        if lane != Column::Todo {
            self.store
                .move_work_task_for_user(&self.project, id, lane, human(), t0())
                .unwrap();
        }
        id
    }

    fn epic(&self, ids: &[i64]) {
        self.store
            .create_epic(
                &self.project,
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
        for id in ids {
            self.store
                .set_task_epic(&self.project, *id, Some(&epic), Actor::Human, t0())
                .unwrap();
        }
    }

    /// A run of the board linked to `task_id` whose session holds a slot: the board runs the card
    /// and shows it Running.
    fn run_on_board(&self, task_id: i64) {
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
                rusqlite::params![work, self.project.as_str(), task_id, Utc::now().timestamp()],
            )
            .unwrap();
        self.conn
            .execute(
                "INSERT INTO scheduler_work (work_id, provider, agent_id)
                 VALUES (?1, 'claude_code', ?2)",
                rusqlite::params![work, self.a],
            )
            .unwrap();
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

    /// The board's run ends: its session gives the slot back.
    fn release(&self) {
        self.conn
            .execute("UPDATE scheduler_dispatches SET state = 'released'", [])
            .unwrap();
    }

    fn give(&self, id: i64, agent: &str) -> Result<(), CliError> {
        self.store
            .assign_task_agent(&self.project, id, Some(agent), &overlay_tasks, t0())
            .map(|_| ())
    }

    fn agent_of(&self, id: i64) -> Option<String> {
        self.store.task(&self.project, id).unwrap().agent_id
    }
}

#[test]
fn a_card_the_board_runs_keeps_its_agent_until_the_run_stops() {
    let fx = fx();
    let id = fx.task(Column::Doing);
    fx.give(id, &fx.a).unwrap();
    fx.run_on_board(id);
    let shown = view::task(&fx.store, &fx.project, id).unwrap();
    assert!(shown.runs_on_board());
    assert_eq!(shown.effective_state(), RunState::Running);
    // The stored state is not Running, so the stored value alone would let the change through.
    assert_ne!(
        fx.store.task(&fx.project, id).unwrap().agent_status,
        RunState::Running
    );

    let error = fx.give(id, &fx.b).unwrap_err();
    assert!(matches!(error, CliError::CardRunning { id: refused } if refused == id));
    assert_eq!(error.code(), "card_running");
    assert_eq!(fx.agent_of(id).as_deref(), Some(fx.a.as_str()));

    // The same agent is no change, so it is not refused.
    fx.give(id, &fx.a).unwrap();

    fx.release();
    fx.give(id, &fx.b).unwrap();
    assert_eq!(fx.agent_of(id).as_deref(), Some(fx.b.as_str()));
}

#[test]
fn a_card_a_session_reported_running_still_goes_back_to_waiting() {
    let fx = fx();
    let id = fx.task(Column::Doing);
    fx.give(id, &fx.a).unwrap();
    fx.store
        .set_agent_status(&fx.project, id, RunState::Running, human(), t0())
        .unwrap();

    fx.give(id, &fx.b).unwrap();
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.agent_id.as_deref(), Some(fx.b.as_str()));
    assert_eq!(task.agent_status, RunState::Paused);
}

#[test]
fn an_epic_whose_card_the_board_runs_keeps_its_agent() {
    let fx = fx();
    let running = fx.task(Column::Doing);
    let waiting = fx.task(Column::Todo);
    fx.epic(&[running, waiting]);
    fx.give(waiting, &fx.a).unwrap();
    fx.run_on_board(running);

    let error = fx.give(waiting, &fx.b).unwrap_err();
    assert!(matches!(error, CliError::EpicCardRunning { id } if id == running));
    assert_eq!(fx.agent_of(waiting).as_deref(), Some(fx.a.as_str()));
    assert_eq!(fx.agent_of(running).as_deref(), Some(fx.a.as_str()));
}

#[test]
fn an_epic_whose_card_a_session_reported_running_is_refused_as_before() {
    let fx = fx();
    let running = fx.task(Column::Doing);
    let waiting = fx.task(Column::Todo);
    fx.epic(&[running, waiting]);
    fx.give(waiting, &fx.a).unwrap();
    fx.store
        .set_agent_status(&fx.project, running, RunState::Running, human(), t0())
        .unwrap();

    let error = fx.give(waiting, &fx.b).unwrap_err();
    assert!(matches!(error, CliError::EpicCardRunning { id } if id == running));
}

#[test]
fn epic_assign_skips_the_card_the_board_runs_and_moves_the_others() {
    let fx = fx();
    let running = fx.task(Column::Doing);
    let waiting = fx.task(Column::Todo);
    fx.epic(&[running, waiting]);
    fx.give(waiting, &fx.a).unwrap();
    fx.run_on_board(running);
    let epic = EpicId::normalize("SHIP").unwrap();

    for dry_run in [true, false] {
        let report = fx
            .store
            .assign_epic_agent(&fx.project, &epic, &fx.b, dry_run, &overlay_tasks, t0())
            .unwrap();
        let row = |id: i64| report.tasks.iter().find(|row| row.id == id).unwrap();
        assert_eq!(row(running).state, EpicAssignState::Skipped, "{dry_run}");
        assert_eq!(row(running).code.as_deref(), Some("card_running"));
        assert_eq!(row(waiting).state, EpicAssignState::Reassigned);
    }
    assert_eq!(fx.agent_of(running).as_deref(), Some(fx.a.as_str()));
    assert_eq!(fx.agent_of(waiting).as_deref(), Some(fx.b.as_str()));
}

#[test]
fn an_agent_whose_card_the_board_runs_outside_doing_cannot_be_deleted() {
    let fx = fx();
    // A card in Todo is not Doing work, but the board may run it.
    let id = fx.task(Column::Todo);
    fx.give(id, &fx.b).unwrap();
    fx.run_on_board(id);
    assert_eq!(
        view::task(&fx.store, &fx.project, id)
            .unwrap()
            .effective_state(),
        RunState::Running
    );

    let error = fx
        .store
        .archive_agent(&fx.project, &fx.b, &overlay_tasks, t0())
        .unwrap_err();
    assert!(matches!(error, CliError::AgentInUse { .. }));

    fx.release();
    fx.store
        .archive_agent(&fx.project, &fx.b, &overlay_tasks, t0())
        .unwrap();
}
