//! A request sent to a card (`message send --task`, `targetTaskId` over HTTP) is a note in that
//! card's inbox, and a card that is Done takes none. Every test uses a temporary data area; the
//! server listens on port 0.

mod common;

use std::path::Path;

use chrono::Utc;
use common::{Running, demo_project, json_error, json_ok, multipart};
use remote_agent_project::domain::{Actor, ChangeContext, Column};
use remote_agent_project::file_store::FileStore;
use serde_json::Value;

/// A project with card 1 in Doing and card 2 in Done.
fn fixture(home: &Path) -> String {
    demo_project(home);
    // An AI card in Todo needs an acceptance condition.
    let description = home.join("description.md");
    std::fs::write(
        &description,
        "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n",
    )
    .unwrap();
    let description = description.display().to_string();
    let (code, _, err) = common::rap(
        home,
        &[
            "--project",
            "Demo",
            "add",
            "Finished work",
            "--assignee",
            "ai",
            "--actor",
            "human",
            "--desc-file",
            &description,
        ],
    );
    assert_eq!(code, 0, "{err}");
    let store = FileStore::open(&home.join("shared"));
    let project = store.project_by_name("Demo").unwrap().id;
    store
        .move_work_task_for_user(
            &project,
            2,
            Column::Done,
            ChangeContext {
                actor: Actor::Human,
                reason: "done".into(),
            },
            Utc::now(),
        )
        .unwrap();
    project.to_string()
}

fn send(extra: &[&str]) -> Vec<String> {
    let mut args = vec!["--project", "Demo", "message", "send", "--actor", "human"];
    args.extend_from_slice(extra);
    args.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn the_cli_sends_a_note_to_a_card_and_refuses_a_done_one() {
    let home = tempfile::tempdir().unwrap();
    fixture(home.path());
    let args = send(&["--task", "1", "--text", "Use the new API."]);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let sent = json_ok(home.path(), &[&["--json"], &args[..]].concat());
    assert_eq!(sent["request"]["targetTaskId"], 1);
    assert_eq!(sent["request"]["delivery"]["state"], "pending");
    assert_eq!(sent["request"]["delivery"]["way"], Value::Null);

    let plain = send(&["--text", "No card."]);
    let plain: Vec<&str> = plain.iter().map(String::as_str).collect();
    let plain = json_ok(home.path(), &[&["--json"], &plain[..]].concat());
    assert_eq!(plain["request"]["targetTaskId"], Value::Null);
    assert_eq!(plain["request"]["delivery"], Value::Null);

    let shown = json_ok(
        home.path(),
        &["--project", "Demo", "--json", "message", "show", "Q-1"],
    );
    assert_eq!(shown["request"]["targetTaskId"], 1);

    let done = send(&["--task", "2", "--text", "Too late."]);
    let done: Vec<&str> = done.iter().map(String::as_str).collect();
    assert_eq!(
        json_error(home.path(), &done),
        (2, "note_target_closed".to_owned())
    );
    let missing = send(&["--task", "99", "--text", "Nowhere."]);
    let missing: Vec<&str> = missing.iter().map(String::as_str).collect();
    assert_eq!(
        json_error(home.path(), &missing),
        (3, "task_not_found".to_owned())
    );
}

#[test]
fn the_api_takes_a_target_and_lists_the_notes_of_a_card() {
    let home = tempfile::tempdir().unwrap();
    let project = fixture(home.path());
    let server = Running::start(home.path());
    let post = |fields: &[(&str, &str)]| {
        let body = multipart("b0und", fields, &[]);
        server.write_multipart(
            "POST",
            &format!("/api/projects/{project}/messages/requests"),
            body,
            "b0und",
        )
    };
    let value = |body: &str| -> Value { serde_json::from_str(body).unwrap() };

    let first = post(&[("text", "First."), ("targetTaskId", "1")]);
    assert_eq!(first.status, 201, "{}", first.body);
    let first = value(&first.body);
    assert_eq!(first["request"]["targetTaskId"], 1);
    assert_eq!(first["request"]["delivery"]["state"], "pending");
    assert_eq!(
        post(&[("text", "Second."), ("targetTaskId", "1")]).status,
        201
    );
    assert_eq!(post(&[("text", "Elsewhere.")]).status, 201);

    let done = post(&[("text", "Late."), ("targetTaskId", "2")]);
    assert_eq!(done.status, 400, "{}", done.body);
    assert_eq!(value(&done.body)["error"]["code"], "note_target_closed");
    assert_eq!(post(&[("text", "x"), ("targetTaskId", "99")]).status, 404);
    assert_eq!(post(&[("text", "x"), ("targetTaskId", "one")]).status, 422);

    let notes = server.get(&format!("/api/projects/{project}/tasks/1/notes"));
    assert_eq!(notes.status, 200, "{}", notes.body);
    let notes = value(&notes.body);
    assert_eq!(notes["taskId"], 1);
    let texts: Vec<_> = notes["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["body"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["First.", "Second."]);
    assert_eq!(
        server
            .get(&format!("/api/projects/{project}/tasks/2/notes"))
            .status,
        200
    );
    assert_eq!(
        server
            .get(&format!("/api/projects/{project}/tasks/99/notes"))
            .status,
        404
    );
}
