//! Notices: questions that need no answer. The agent decided and kept going, so no card waits,
//! no run is paused, and nothing counts as unanswered. A notice closes by "Got it" or by itself
//! after a while; "Redo" files a note for the card's agent.

mod common;

use std::path::PathBuf;

use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use board_core::file_store::model::Choice;
use board_core::file_store::qa::{AnswerVia, NOTICE_OK, QuestionKind};
use board_core::file_store::{AnswerItem, AskInput, AskQuestion, FileStore};
use chrono::{Duration, Utc};
use common::{Running, connect_default_agent, demo_project, json_ok, run_cli_with_connection};
use serde_json::json;

struct Fixture {
    _root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let shared: PathBuf = root.path().join("shared");
    let store = FileStore::open(&shared);
    let project = store.create_project("Notices", Utc::now()).unwrap().id;
    Fixture {
        _root: root,
        store,
        project,
    }
}

fn choice(id: &str, label: &str) -> Choice {
    Choice {
        id: id.into(),
        label: label.into(),
    }
}

impl Fixture {
    fn task(&self) -> i64 {
        let id = self
            .store
            .create_task(
                &self.project,
                NewTask {
                    title: "Work".into(),
                    description:
                        "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n"
                            .into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                Utc::now(),
            )
            .unwrap()
            .id;
        let ctx = ChangeContext {
            actor: Actor::Ai,
            reason: "Start".into(),
        };
        self.store
            .move_work_task(&self.project, id, Column::Doing, ctx, Utc::now())
            .unwrap();
        id
    }

    fn ask(
        &self,
        kind: QuestionKind,
        choices: Vec<Choice>,
        task: i64,
        at: chrono::DateTime<Utc>,
    ) -> Result<String, board_core::error::CliError> {
        self.store
            .ask_questions(
                &self.project,
                AskInput {
                    held: false,
                    urgent: None,
                    kind,
                    actor: Actor::Ai,
                    questions: vec![AskQuestion {
                        body: "Used the smaller plan.".into(),
                        choices,
                        recommended_choice_id: None,
                        tasks: Vec::new(),
                        images: Vec::new(),
                    }],
                    tasks: vec![task],
                },
                at,
            )
            .map(|mut asked| asked.remove(0).id)
    }

    fn answer(&self, id: &str, choice: &str) {
        self.store
            .answer_questions(
                &self.project,
                vec![AnswerItem {
                    question_id: id.into(),
                    choice_id: Some(choice.into()),
                    text: None,
                    images: Vec::new(),
                }],
                AnswerVia::Ui,
                Utc::now(),
            )
            .unwrap();
    }
}

#[test]
fn a_notice_makes_no_card_wait_and_pauses_no_run() {
    let f = fixture();
    let task = f.task();
    let before = f.store.task(&f.project, task).unwrap();
    let id = f
        .ask(
            QuestionKind::Notice,
            vec![choice("redo", "Redo")],
            task,
            Utc::now(),
        )
        .unwrap();

    let after = f.store.task(&f.project, task).unwrap();
    assert!(!after.awaiting_answer);
    assert!(after.open_question_ids.is_empty());
    assert_eq!(after.agent_status, before.agent_status);
    assert!(after.question_ids.contains(&id), "the card still shows it");

    // The choices are ok first, then the ones the agent offered, then the board's other; ok is
    // the default.
    let view = f.store.message(&f.project, &id).unwrap();
    let json = serde_json::to_value(&view).unwrap();
    assert_eq!(json["notice"], true);
    assert_eq!(json["recommendedChoiceId"], NOTICE_OK);
    let ids: Vec<&str> = json["choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["ok", "redo", "other"]);
    assert_eq!(view.state(), "open");

    // A decision on the same card still makes it wait; the notice does not count with it.
    f.ask(
        QuestionKind::Decision,
        vec![choice("a", "A"), choice("b", "B")],
        task,
        Utc::now(),
    )
    .unwrap();
    let waiting = f.store.task(&f.project, task).unwrap();
    assert!(waiting.awaiting_answer);
    assert_eq!(waiting.open_question_ids.len(), 1);
}

#[test]
fn a_notice_offers_only_ok_redo_and_stop() {
    let f = fixture();
    let task = f.task();
    let refused = f.ask(
        QuestionKind::Notice,
        vec![choice("a", "A"), choice("b", "B")],
        task,
        Utc::now(),
    );
    assert!(refused.is_err());
    let bare = f
        .ask(QuestionKind::Notice, Vec::new(), task, Utc::now())
        .unwrap();
    let json = serde_json::to_value(f.store.message(&f.project, &bare).unwrap()).unwrap();
    assert_eq!(
        json["choices"],
        json!([
            {"id": "ok", "label": "Got it"},
            {"id": "other", "label": "Other (write in the note)"}
        ])
    );
    // The board adds other itself; a notice that offers it is refused.
    assert!(
        f.ask(
            QuestionKind::Notice,
            vec![choice("other", "Other")],
            task,
            Utc::now()
        )
        .is_err()
    );
}

#[test]
fn got_it_closes_a_notice() {
    let f = fixture();
    let task = f.task();
    let id = f
        .ask(QuestionKind::Notice, Vec::new(), task, Utc::now())
        .unwrap();
    f.answer(&id, "ok");
    assert_eq!(f.store.message(&f.project, &id).unwrap().state(), "closed");
}

#[test]
fn other_with_a_note_closes_a_notice_and_the_note_is_in_the_history() {
    let f = fixture();
    let task = f.task();
    let id = f
        .ask(QuestionKind::Notice, Vec::new(), task, Utc::now())
        .unwrap();
    f.store
        .answer_questions(
            &f.project,
            vec![AnswerItem {
                question_id: id.clone(),
                choice_id: Some("other".into()),
                text: Some("Keep the larger plan next time.".into()),
                images: Vec::new(),
            }],
            AnswerVia::Ui,
            Utc::now(),
        )
        .unwrap();
    assert_eq!(f.store.message(&f.project, &id).unwrap().state(), "closed");
    let history = f.store.task(&f.project, task).unwrap().history;
    assert!(
        history
            .iter()
            .any(|h| h.reason.contains("Keep the larger plan next time.")),
        "{history:?}"
    );
}

#[test]
fn a_notice_nobody_answered_closes_itself_after_seven_days() {
    let f = fixture();
    let task = f.task();
    let asked_at = Utc::now();
    let id = f
        .ask(QuestionKind::Notice, Vec::new(), task, asked_at)
        .unwrap();
    let decision = f
        .ask(
            QuestionKind::Decision,
            vec![choice("a", "A"), choice("b", "B")],
            task,
            asked_at,
        )
        .unwrap();

    let early = f
        .store
        .close_expired_notices(&f.project, asked_at + Duration::days(6))
        .unwrap();
    assert!(early.is_empty());
    let closed = f
        .store
        .close_expired_notices(&f.project, asked_at + Duration::days(8))
        .unwrap();
    assert_eq!(closed, vec![id.clone()]);
    assert_eq!(
        f.store.message(&f.project, &id).unwrap().state(),
        "withdrawn"
    );
    // A decision is never closed by time.
    assert_eq!(
        f.store.message(&f.project, &decision).unwrap().state(),
        "open"
    );
    // A second sweep finds nothing left.
    assert!(
        f.store
            .close_expired_notices(&f.project, asked_at + Duration::days(9))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn redo_of_a_notice_files_a_note_for_the_card_and_the_board_lists_it_apart() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let secret = connect_default_agent(home.path(), "Demo");
    let questions = json!({"questions": [{
        "body": "Used the smaller plan.",
        "choices": [{"id": "redo", "label": "Redo"}, {"id": "stop", "label": "Stop"}]
    }]})
    .to_string();
    let (code, out, err) = run_cli_with_connection(
        home.path(),
        &secret,
        &[
            "--project",
            "Demo",
            "message",
            "ask",
            "--actor",
            "ai",
            "--task",
            "1",
            "--questions-json",
            &questions,
            "--no-wait",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let first: serde_json::Value = serde_json::from_str(out.lines().next().unwrap()).unwrap();
    assert_eq!(first["questions"], json!([{"id": "Q-1", "kind": "notice"}]));

    let pid = json_ok(home.path(), &["project", "ls", "--json"])["projects"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let server = Running::start(home.path());
    let summary = server.get(&format!("/api/projects/{pid}/summary")).json();
    // Not an unanswered question, and the card does not wait; the message list marks it.
    assert_eq!(summary["questions"], json!([]));
    assert_eq!(summary["tasks"][0]["awaitingAnswer"], false);
    assert_eq!(summary["messages"][0]["notice"], true);

    let body = json!({"answers": [{"questionId": "Q-1", "choiceId": "redo"}]}).to_string();
    let answered = server.write(
        "POST",
        &format!("/api/projects/{pid}/messages/answers"),
        Some(&body),
    );
    assert_eq!(answered.status, 200, "{}", answered.body);
    let listed = server
        .get(&format!("/api/projects/{pid}/messages?type=request"))
        .json();
    let note = &listed["messages"][0];
    assert_eq!(note["targetTaskId"], 1);
    assert!(
        note["body"]
            .as_str()
            .unwrap()
            .starts_with("The person asked you to redo what you decided:"),
        "{note}"
    );
    server.stop();
}
