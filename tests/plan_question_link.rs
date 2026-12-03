//! A question asked by the planning session of a request is recorded on that request, from the
//! session's connection; any other question is not.

use std::sync::Mutex;

use board_core::domain::{Actor, ProjectId};
use board_core::file_store::model::Choice;
use board_core::file_store::qa::{MessageView, QuestionKind};
use board_core::file_store::{AskInput, AskQuestion, FileStore, RunScope, enter_session_writes};
use chrono::{DateTime, TimeZone, Utc};

static SESSION_ENV_LOCK: Mutex<()> = Mutex::new(());

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 3, 9, 0, 0).unwrap()
}

struct Fx {
    root: tempfile::TempDir,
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
            "Planner",
            board_core::file_store::AgentRoles::BOTH,
            Some("claude-code"),
            t0(),
        )
        .unwrap();
    Fx {
        root,
        store,
        project,
    }
}

fn as_secret(secret: Option<&str>) {
    // SAFETY: the callers hold SESSION_ENV_LOCK and run on one thread.
    unsafe {
        match secret {
            Some(secret) => std::env::set_var("AGBOARD_CONNECTION_SECRET", secret),
            None => std::env::remove_var("AGBOARD_CONNECTION_SECRET"),
        }
    }
}

impl Fx {
    fn secret_of(&self, run: RunScope) -> String {
        self.store
            .open_board_run_connection(&self.project, "A-1", "claude-code", "board run", run, t0())
            .unwrap()
            .secret
    }

    /// Ask one decision as a session would, with `secret` as its connection, or as the web
    /// server when `secret` is `None`.
    fn ask(&self, secret: Option<&str>) -> String {
        as_secret(secret);
        let _session = secret.map(|_| enter_session_writes(self.root.path().join("data")));
        let asked = self
            .store
            .ask_questions(
                &self.project,
                AskInput {
                    actor: Actor::Ai,
                    held: false,
                    urgent: None,
                    kind: QuestionKind::Decision,
                    questions: vec![AskQuestion {
                        body: "Split it into two epics?".into(),
                        choices: ["one", "two"]
                            .into_iter()
                            .map(|id| Choice {
                                id: id.into(),
                                label: format!("{id} epic(s)"),
                            })
                            .collect(),
                        recommended_choice_id: None,
                        tasks: Vec::new(),
                        images: Vec::new(),
                    }],
                    tasks: Vec::new(),
                },
                t0(),
            )
            .unwrap();
        as_secret(None);
        asked[0].id.clone()
    }

    fn request_of(&self, id: &str) -> Option<String> {
        match self.store.message(&self.project, id).unwrap() {
            MessageView::Question(q) => q.request_id,
            MessageView::Request(_) => panic!("{id} is a question"),
        }
    }
}

#[test]
fn a_question_of_a_planning_session_names_its_request() {
    let _env = SESSION_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let fx = fx();
    let secret = fx.secret_of(RunScope::Request {
        request_id: "Q-9".into(),
    });
    let id = fx.ask(Some(&secret));
    assert_eq!(fx.request_of(&id).as_deref(), Some("Q-9"));
    // `message show --json` prints the view: the request is in it.
    let json = serde_json::to_value(fx.store.message(&fx.project, &id).unwrap()).unwrap();
    assert_eq!(json["requestId"], "Q-9");
    // The file keeps it, so the list of messages carries it as well.
    let listed = fx.store.messages(&fx.project).unwrap();
    assert!(listed.iter().any(|m| matches!(m,
        MessageView::Question(q) if q.id == id && q.request_id.as_deref() == Some("Q-9"))));
}

#[test]
fn a_question_of_a_card_run_or_of_no_session_names_no_request() {
    let _env = SESSION_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let fx = fx();
    let card = fx.secret_of(RunScope::Card { task_id: 1 });
    let from_card = fx.ask(Some(&card));
    assert_eq!(fx.request_of(&from_card), None);
    let json = serde_json::to_value(fx.store.message(&fx.project, &from_card).unwrap()).unwrap();
    assert!(json.get("requestId").is_none());
    let from_server = fx.ask(None);
    assert_eq!(fx.request_of(&from_server), None);
    // A secret that no longer opens a connection links nothing and refuses nothing.
    let unknown = fx.ask(Some("agboard_cs_unknown"));
    assert_eq!(fx.request_of(&unknown), None);
}
