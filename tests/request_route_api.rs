//! A request sent to a card over HTTP goes by the card's state: a card that waits for an
//! answer takes it as the free-text answer to its open question (lowest number), or, when the
//! person says it is a different request, withdraws the question and keeps the request as a
//! note. Every test uses a temporary data area; the server listens on port 0.

mod common;

use std::path::Path;

use common::{Running, json_ok, multipart, run_cli};
use serde_json::Value;

/// A project with card 1 (AI) that has asked two questions, Q-1 and Q-2, and card 2 with none.
fn fixture(home: &Path) -> String {
    let (code, _, err) = run_cli(home, &["project", "create", "Demo"]);
    assert_eq!(code, 0, "{err}");
    // An AI card in Todo needs an acceptance condition.
    let description = home.join("description.md");
    std::fs::write(
        &description,
        "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n",
    )
    .unwrap();
    let description = description.display().to_string();
    for title in ["Waiting work", "Free work"] {
        json_ok(
            home,
            &[
                "--project",
                "Demo",
                "add",
                title,
                "--assignee",
                "ai",
                "--actor",
                "human",
                "--desc-file",
                &description,
                "--json",
            ],
        );
    }
    for body in ["First question?", "Second question?"] {
        let questions = serde_json::json!({"questions": [{"body": body, "choices": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}]}]}).to_string();
        json_ok(
            home,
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
                "--kind",
                "decision",
                "--json",
            ],
        );
    }
    let store = board_core::file_store::FileStore::open(&home.join("shared"));
    store.project_by_name("Demo").unwrap().id.to_string()
}

fn post(server: &Running, project: &str, fields: &[(&str, &str)]) -> (u16, Value) {
    let reply = server.write_multipart(
        "POST",
        &format!("/api/projects/{project}/messages/requests"),
        multipart("b0und", fields, &[]),
        "b0und",
    );
    let body = serde_json::from_str(&reply.body).unwrap_or(Value::Null);
    (reply.status, body)
}

fn question(home: &Path, id: &str) -> Value {
    json_ok(
        home,
        &["--project", "Demo", "--json", "message", "show", id],
    )["question"]
        .clone()
}

#[test]
fn a_request_to_a_waiting_card_is_the_answer_to_its_lowest_open_question() {
    let home = tempfile::tempdir().unwrap();
    let project = fixture(home.path());
    let server = Running::start(home.path());

    let (status, body) = post(
        &server,
        &project,
        &[("text", "Take the blue one."), ("targetTaskId", "1")],
    );
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["answered"]["id"], "Q-1");
    assert_eq!(body["answered"]["status"], "answered");
    assert_eq!(body["answered"]["reply"]["text"], "Take the blue one.");

    let first = question(home.path(), "Q-1");
    assert_eq!(first["status"], "answered");
    assert_eq!(first["reply"]["text"], "Take the blue one.");
    assert_eq!(question(home.path(), "Q-2")["status"], "open");

    // No note was made: the request was an answer.
    let notes = server.get(&format!("/api/projects/{project}/tasks/1/notes"));
    assert_eq!(
        serde_json::from_str::<Value>(&notes.body).unwrap()["notes"],
        serde_json::json!([])
    );

    // The next request answers the next question; when none is left it is a note.
    let (status, body) = post(
        &server,
        &project,
        &[("text", "Second."), ("targetTaskId", "1")],
    );
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["answered"]["id"], "Q-2");
    let (status, body) = post(
        &server,
        &project,
        &[("text", "A note."), ("targetTaskId", "1")],
    );
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["request"]["targetTaskId"], 1);
    assert_eq!(body["request"]["delivery"]["state"], "pending");
    server.stop();
}

#[test]
fn a_different_request_withdraws_the_question_and_stays_a_note() {
    let home = tempfile::tempdir().unwrap();
    let project = fixture(home.path());
    let server = Running::start(home.path());

    let (status, body) = post(
        &server,
        &project,
        &[
            ("text", "Forget that; do this instead."),
            ("targetTaskId", "1"),
            ("ifAwaiting", "withdraw"),
        ],
    );
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["withdrawnQuestionId"], "Q-1");
    assert_eq!(body["request"]["targetTaskId"], 1);
    assert_eq!(body["request"]["body"], "Forget that; do this instead.");

    let first = question(home.path(), "Q-1");
    assert_eq!(first["status"], "withdrawn");
    assert_eq!(first["reply"], Value::Null, "no answer is recorded");
    assert_eq!(question(home.path(), "Q-2")["status"], "open");
    let notes = server.get(&format!("/api/projects/{project}/tasks/1/notes"));
    assert_eq!(
        serde_json::from_str::<Value>(&notes.body).unwrap()["notes"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    server.stop();
}

#[test]
fn a_card_that_waits_for_no_one_keeps_the_request_as_a_note_whatever_the_choice() {
    let home = tempfile::tempdir().unwrap();
    let project = fixture(home.path());
    let server = Running::start(home.path());
    for extra in [None, Some(("ifAwaiting", "withdraw"))] {
        let mut fields = vec![("text", "Hello."), ("targetTaskId", "2")];
        fields.extend(extra);
        let (status, body) = post(&server, &project, &fields);
        assert_eq!(status, 201, "{body}");
        assert_eq!(body["request"]["targetTaskId"], 2);
        assert!(body.get("withdrawnQuestionId").is_none());
    }
    let (status, body) = post(&server, &project, &[("text", "No card.")]);
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["request"]["targetTaskId"], Value::Null);
    let (status, _) = post(
        &server,
        &project,
        &[
            ("text", "x"),
            ("targetTaskId", "2"),
            ("ifAwaiting", "maybe"),
        ],
    );
    assert_eq!(status, 422);
    server.stop();
}
