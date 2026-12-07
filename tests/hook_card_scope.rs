//! A session the board started for a card (or an epic) is handed the progress table of those
//! cards only, and is told again only when they change. Every other session keeps the whole
//! table. Every test uses a temporary data area.

use std::io::Cursor;
use std::sync::Mutex;

use board_core::agent::hook;
use board_core::business::store::model::NewEpic;
use board_core::business::store::validate::EpicId;
use board_core::business::store::{AgentRoles, FileStore, RunScope};
use board_core::domain::{Actor, Assignee, NewTask, ProjectId};
use chrono::Utc;

/// The connection secret is a process-wide environment variable.
static ENV_LOCK: Mutex<()> = Mutex::new(());

const SECRET_ENV: &str = "AGBOARD_CONNECTION_SECRET";

struct Fx {
    root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Alpha", Utc::now()).unwrap().id;
    store
        .register_agent(
            &project,
            "Coder",
            AgentRoles::NONE,
            Some("claude-code"),
            Utc::now(),
        )
        .unwrap();
    Fx {
        root,
        store,
        project,
    }
}

impl Fx {
    /// A Todo card of the agent, in `epic` when given.
    fn card(&self, title: &str, epic: Option<&str>) -> i64 {
        let new = NewTask {
            title: title.into(),
            description:
                "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n".into(),
            assignee: Assignee::Ai,
            actor: Actor::Human,
            draft: None,
        };
        let id = self
            .store
            .create_task(&self.project, new, Utc::now())
            .unwrap()
            .id;
        self.store
            .assign_task_agent(
                &self.project,
                id,
                Some("A-1"),
                &board_core::system::runs::state::overlay_tasks,
                Utc::now(),
            )
            .unwrap();
        if let Some(epic) = epic {
            let epic = EpicId::normalize(epic).unwrap();
            self.store
                .set_task_epic(&self.project, id, Some(&epic), Actor::Human, Utc::now())
                .unwrap();
        }
        id
    }

    fn epic(&self, id: &str) {
        let new = NewEpic {
            id: id.into(),
            name: format!("Epic {id}"),
            color: Some("#7C3AED".into()),
            draft: None,
            document: Some("Goal.\n".into()),
        };
        self.store
            .create_epic(&self.project, new, Utc::now())
            .unwrap();
    }

    /// The secret of a connection the board opened for `run`.
    fn launch(&self, run: RunScope) -> String {
        self.store
            .open_board_run_connection(
                &self.project,
                "A-1",
                "claude-code",
                "board run",
                run,
                None,
                Utc::now(),
            )
            .unwrap()
            .secret
    }

    fn event(&self, event: &str) -> Option<String> {
        let input = serde_json::json!({"hook_event_name": event, "session_id": "s1"});
        hook::run(
            "claude",
            &mut Cursor::new(input.to_string().into_bytes()),
            &self.root.path().join("shared"),
            Some("Alpha"),
        )
    }

    /// A progress note: it moves the board version and shows nowhere in the table.
    fn note(&self, id: i64) {
        self.store
            .add_history(&self.project, id, Some("Progress."), Utc::now())
            .unwrap();
    }

    /// A change the table shows: the card's title.
    fn retitle(&self, id: i64, title: &str) {
        self.store
            .edit_task(&self.project, id, Some(title), None, Utc::now())
            .unwrap();
    }
}

/// Runs `body` as a process that holds `secret`, or none.
fn with_secret<T>(secret: Option<&str>, body: impl FnOnce() -> T) -> T {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    match secret {
        Some(secret) => unsafe { std::env::set_var(SECRET_ENV, secret) },
        None => unsafe { std::env::remove_var(SECRET_ENV) },
    }
    let out = body();
    unsafe { std::env::remove_var(SECRET_ENV) };
    out
}

fn table(output: &Option<String>) -> String {
    output
        .as_deref()
        .filter(|text| text.contains("AGBOARD_PROGRESS"))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn a_card_run_sees_its_own_card_and_a_session_with_no_connection_sees_all() {
    let fx = fx();
    fx.card("ownwork", None);
    fx.card("otherwork", None);
    let secret = fx.launch(RunScope::Card { task_id: 1 });

    let scoped = with_secret(Some(&secret), || table(&fx.event("SessionStart")));
    assert!(scoped.contains("ownwork"), "{scoped}");
    assert!(!scoped.contains("otherwork"), "{scoped}");

    let whole = with_secret(None, || table(&fx.event("SessionStart")));
    assert!(whole.contains("ownwork") && whole.contains("otherwork"));
}

#[test]
fn a_card_run_is_not_told_again_when_another_card_changes_but_is_when_its_own_does() {
    let fx = fx();
    let own = fx.card("ownwork", None);
    let other = fx.card("otherwork", None);
    let secret = fx.launch(RunScope::Card { task_id: own });
    with_secret(Some(&secret), || {
        assert!(table(&fx.event("SessionStart")).contains("ownwork"));
        assert_eq!(fx.event("PostToolUse"), None);

        fx.note(other);
        fx.card("thirdwork", None);
        assert_eq!(fx.event("PostToolUse"), None, "another card changed");

        fx.retitle(own, "ownwork renamed");
        let changed = table(&fx.event("PostToolUse"));
        assert!(changed.contains("ownwork renamed"), "{changed}");
        assert!(!changed.contains("otherwork"), "{changed}");
        assert_eq!(fx.event("PostToolUse"), None);
    });
}

#[test]
fn an_unscoped_session_is_told_again_whenever_the_board_changes() {
    let fx = fx();
    let own = fx.card("ownwork", None);
    let other = fx.card("otherwork", None);
    with_secret(None, || {
        assert!(!table(&fx.event("SessionStart")).is_empty());
        assert_eq!(fx.event("PostToolUse"), None);
        fx.note(other);
        assert!(table(&fx.event("PostToolUse")).contains("otherwork"));
        fx.retitle(own, "ownwork renamed");
        assert!(!table(&fx.event("PostToolUse")).is_empty());
    });
}

#[test]
fn an_epic_run_sees_the_cards_of_its_epic_only() {
    let fx = fx();
    fx.epic("ONE");
    fx.epic("TWO");
    let first = fx.card("firstwork", Some("ONE"));
    fx.card("secondwork", Some("ONE"));
    let other_epic = fx.card("elsewhere", Some("TWO"));
    fx.card("loosework", None);
    let secret = fx.launch(RunScope::Epic {
        epic_id: "ONE".into(),
    });

    with_secret(Some(&secret), || {
        let scoped = table(&fx.event("SessionStart"));
        assert!(scoped.contains("firstwork") && scoped.contains("secondwork"));
        assert!(!scoped.contains("elsewhere"), "{scoped}");
        assert!(!scoped.contains("loosework"), "{scoped}");
        assert!(!scoped.contains("Epic TWO"), "{scoped}");

        fx.note(other_epic);
        assert_eq!(fx.event("PostToolUse"), None);
        fx.retitle(first, "firstwork renamed");
        assert!(table(&fx.event("PostToolUse")).contains("firstwork renamed"));
    });
}

#[test]
fn a_planning_run_gets_nothing_from_the_hooks() {
    let fx = fx();
    let own = fx.card("ownwork", None);
    fx.card("otherwork", None);
    // AI cards wait in Todo: the Stop checklist of a session with no connection asks to pick one up.
    let checklist = with_secret(None, || fx.event("Stop"));
    assert!(checklist.is_some_and(|text| text.contains("block")));
    let secret = fx.launch(RunScope::Request {
        request_id: "Q-1".into(),
    });
    with_secret(Some(&secret), || {
        assert_eq!(fx.event("SessionStart"), None);
        fx.retitle(own, "ownwork renamed");
        assert_eq!(fx.event("PostToolUse"), None);
        assert_eq!(fx.event("PostToolUseFailure"), None);
        assert_eq!(fx.event("Stop"), None);
    });
    // A session with no connection is still told.
    let whole = with_secret(None, || table(&fx.event("SessionStart")));
    assert!(whole.contains("ownwork renamed") && whole.contains("otherwork"));
}

#[test]
fn a_card_run_still_gets_its_table_from_the_hooks() {
    let fx = fx();
    let own = fx.card("ownwork", None);
    let secret = fx.launch(RunScope::Card { task_id: own });
    with_secret(Some(&secret), || {
        assert!(table(&fx.event("SessionStart")).contains("ownwork"));
        fx.retitle(own, "ownwork renamed");
        assert!(table(&fx.event("PostToolUse")).contains("ownwork renamed"));
    });
}

#[test]
fn requests_to_other_cards_are_left_out_of_a_card_runs_table() {
    use board_core::business::decisions::SendRequestInput;
    let fx = fx();
    let own = fx.card("ownwork", None);
    let other = fx.card("otherwork", None);
    for (target, text) in [(own, "for the own card"), (other, "for the other card")] {
        let input = SendRequestInput {
            text: text.into(),
            images: vec![],
            target: Some(target),
            agent_id: None,
        };
        fx.store
            .send_request(&fx.project, input, Utc::now())
            .unwrap();
    }
    let secret = fx.launch(RunScope::Card { task_id: own });
    let scoped = with_secret(Some(&secret), || table(&fx.event("SessionStart")));
    assert!(scoped.contains("for the own card"), "{scoped}");
    assert!(!scoped.contains("for the other card"), "{scoped}");
}
