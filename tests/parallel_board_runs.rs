//! Several cards of one agent run side by side: every board run has its own connection, only a
//! new run of the same card replaces it, and a session connection keeps its one-per-agent rule.

use board_core::business::store::session_secret::load_secret;
use std::sync::Mutex;

use board_core::business::results::ResultInput;
use board_core::business::store::{Connected, FileStore, RunScope, enter_session_writes};
use board_core::domain::{Actor, Assignee, Column, NewTask, ProjectId, ResultKind, RunState};
use chrono::{DateTime, Duration, TimeZone, Utc};

static SESSION_ENV_LOCK: Mutex<()> = Mutex::new(());

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 30, 9, 0, 0).unwrap()
}

struct Fx {
    _root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
}

/// The id of the connection shown with agent A-1, if it has one.
fn active_connection(fx: &Fx) -> Option<String> {
    fx.store.list_agents(&fx.project).unwrap()[0]
        .connection
        .as_ref()
        .map(|connection| connection.id.clone())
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
    /// A Todo card of A-1 with one acceptance condition.
    fn card(&self) -> i64 {
        let id = self
            .store
            .create_task(
                &self.project,
                NewTask {
                    title: "work".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\nPlan.\n"
                        .to_string(),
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
        id
    }

    /// What the board does when it launches the session of a card.
    fn launch(&self, id: i64, at: DateTime<Utc>) -> Connected {
        let connected = self
            .store
            .open_board_run_connection(
                &self.project,
                "A-1",
                "claude-code",
                "board run",
                RunScope::Card { task_id: id },
                None,
                at,
            )
            .unwrap();
        assert!(
            self.store
                .mark_board_run_started(&self.project, id, &connected.connection.id, at)
                .unwrap()
        );
        connected
    }

    fn state(&self, id: i64) -> RunState {
        self.store.task(&self.project, id).unwrap().agent_status
    }

    fn connected(&self, secret: &str) -> bool {
        self.store
            .verify_connection(&self.project, secret, t0())
            .is_ok()
    }

    fn last_reason(&self, id: i64) -> String {
        self.store
            .task(&self.project, id)
            .unwrap()
            .history
            .last()
            .unwrap()
            .reason
            .clone()
    }
}

fn as_secret(secret: &str) {
    // SAFETY: the callers hold SESSION_ENV_LOCK and run on one thread.
    unsafe { std::env::set_var("AGBOARD_CONNECTION_SECRET", secret) };
}

fn result() -> ResultInput {
    ResultInput {
        kind: ResultKind::Progress,
        title: Some("Done a part".into()),
        summary: "A part is done.".into(),
        link: None,
        images: Vec::new(),
        key: None,
        published: None,
        plan: None,
    }
}

#[test]
fn a_later_run_of_another_card_leaves_the_earlier_run_connected() {
    let fx = fx();
    let first = fx.card();
    let second = fx.card();
    let a = fx.launch(first, t0());
    let b = fx.launch(second, t0());
    assert_ne!(a.connection.id, b.connection.id);
    assert!(
        fx.connected(&a.secret),
        "the earlier run lost its connection"
    );
    assert!(fx.connected(&b.secret));
    // The board writes no run state to the cards: it derives the state from the runs.
    for id in [first, second] {
        assert_eq!(fx.state(id), RunState::Idle);
    }
    let task = fx.store.task(&fx.project, first).unwrap();
    assert_eq!(task.run_connection_id, None);
    assert!(
        !fx.last_reason(first).contains("switched"),
        "the earlier card was told it was switched to another session"
    );
    // The stale-run sweep finds both connections live and leaves both cards running.
    assert!(
        fx.store
            .release_stale_runs(&fx.project, t0() + Duration::minutes(1))
            .unwrap()
            .is_empty()
    );
    // The end of one run revokes only its own connection and writes no card.
    let paused = fx
        .store
        .revoke_board_connection(&fx.project, &b.connection.id, t0())
        .unwrap();
    assert!(paused.is_empty());
    assert!(!fx.connected(&b.secret));
    assert_eq!(fx.state(first), RunState::Idle);
    assert_eq!(fx.state(second), RunState::Idle);
    assert!(fx.connected(&a.secret));
}

#[test]
fn a_new_run_of_the_same_card_replaces_its_earlier_run_only() {
    let fx = fx();
    let card = fx.card();
    let other = fx.card();
    let old = fx.launch(card, t0());
    let neighbour = fx.launch(other, t0());
    let new = fx
        .store
        .open_board_run_connection(
            &fx.project,
            "A-1",
            "claude-code",
            "board run",
            RunScope::Card { task_id: card },
            None,
            t0(),
        )
        .unwrap();
    assert!(!fx.connected(&old.secret));
    assert!(fx.connected(&new.secret));
    assert!(fx.connected(&neighbour.secret));
    // The replaced run writes nothing to its card: the new run's state is derived.
    assert_eq!(fx.state(card), RunState::Idle);
    assert!(!fx.last_reason(card).contains("again in a new session"));
    assert_eq!(fx.state(other), RunState::Idle);
}

#[test]
fn a_planning_run_cuts_off_no_card_run() {
    let fx = fx();
    let card = fx.card();
    let run = fx.launch(card, t0());
    let plan = fx
        .store
        .open_board_run_connection(
            &fx.project,
            "A-1",
            "claude-code",
            "board run",
            RunScope::Request {
                request_id: "Q-1".into(),
            },
            None,
            t0(),
        )
        .unwrap();
    let again = fx
        .store
        .open_board_run_connection(
            &fx.project,
            "A-1",
            "claude-code",
            "board run",
            RunScope::Request {
                request_id: "Q-1".into(),
            },
            None,
            t0(),
        )
        .unwrap();
    for secret in [&run.secret, &plan.secret, &again.secret] {
        assert!(fx.connected(secret));
    }
    assert_eq!(fx.state(card), RunState::Idle);
}

#[test]
fn a_session_connection_replaces_only_the_agents_earlier_session_connection() {
    let fx = fx();
    let card = fx.card();
    let run = fx.launch(card, t0());
    let first = fx
        .store
        .open_board_connection(&fx.project, "A-1", "claude-code", "claude:1", t0())
        .unwrap();
    let second = fx
        .store
        .open_board_connection(&fx.project, "A-1", "claude-code", "claude:2", t0())
        .unwrap();
    assert!(!fx.connected(&first.secret));
    assert!(fx.connected(&second.secret));
    assert!(fx.connected(&run.secret));
    assert_eq!(fx.state(card), RunState::Idle);
    // The agent is shown with its session connection.
    assert_eq!(active_connection(&fx), Some(second.connection.id));
}

#[test]
fn each_parallel_run_writes_its_own_card_to_the_end() {
    let _env = SESSION_ENV_LOCK.lock().unwrap();
    let fx = fx();
    let first = fx.card();
    let second = fx.card();
    let a = fx.launch(first, t0());
    let b = fx.launch(second, t0());
    let _session = enter_session_writes(load_secret);
    for (id, secret) in [(first, &a.secret), (second, &b.secret), (first, &a.secret)] {
        as_secret(secret);
        fx.store
            .add_history(&fx.project, id, Some("progress"), t0())
            .unwrap();
        fx.store
            .add_result(&fx.project, id, result(), t0())
            .unwrap();
    }
    for (id, secret) in [(first, &a.secret), (second, &b.secret)] {
        as_secret(secret);
        fx.store
            .check_acceptance_as_agent(&fx.project, id, "AC-1", t0())
            .unwrap();
    }
    for id in [first, second] {
        let task = fx.store.task(&fx.project, id).unwrap();
        assert!(task.acceptance.iter().all(|c| c.done));
        assert_ne!(task.task_status, Column::Todo);
    }
    // SAFETY: SESSION_ENV_LOCK is held.
    unsafe { std::env::remove_var("AGBOARD_CONNECTION_SECRET") };
}
