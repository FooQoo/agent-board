//! `message answer` goes through the board's own answer route, so what follows an answer on the
//! screen happens from the command line too, and no server means no answer.

mod common;

use common::{
    Running, connect_default_agent, demo_project, json_ok, run_cli, run_cli_with_connection,
};
use serde_json::{Value, json};

const DECISION: &str = r#"{"questions":[{"body":"Keep the data?","choices":[{"id":"keep","label":"Keep"},{"id":"drop","label":"Drop"}]}]}"#;
const NOTICE: &str = r#"{"questions":[{"body":"Used the smaller plan.","choices":[{"id":"redo","label":"Redo"},{"id":"stop","label":"Stop"}]}]}"#;

/// A project with one open question about card 1.
fn asked(home: &std::path::Path, questions: &str) {
    let kind = if questions == DECISION {
        "decision"
    } else {
        "notice"
    };
    demo_project(home);
    let secret = connect_default_agent(home, "Demo");
    let (code, _, err) = run_cli_with_connection(
        home,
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
            questions,
            "--no-wait",
            "--kind",
            kind,
            "--json",
        ],
    );
    assert_eq!(code, 0, "{err}");
}

fn answer(home: &std::path::Path, via: &str, extra: &[&str]) -> (i32, String, String) {
    let mut args = vec![
        "--project",
        "Demo",
        "message",
        "answer",
        "Q-1",
        "--actor",
        "human",
        "--via",
        via,
    ];
    args.extend_from_slice(extra);
    run_cli(home, &args)
}

fn question(home: &std::path::Path) -> Value {
    json_ok(
        home,
        &["--project", "Demo", "message", "show", "Q-1", "--json"],
    )["question"]
        .clone()
}

fn project_id(home: &std::path::Path) -> String {
    json_ok(home, &["project", "ls", "--json"])["projects"][0]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn without_a_server_and_autostart_the_answer_fails_and_records_nothing() {
    let home = tempfile::tempdir().unwrap();
    asked(home.path(), DECISION);
    let (code, _, err) = answer(home.path(), "chat", &["--choice", "keep", "--json"]);
    assert_eq!(code, 1);
    let error: Value = serde_json::from_str(err.trim()).unwrap();
    assert_eq!(error["error"]["code"], "board_unavailable");
    assert_eq!(question(home.path())["status"], "open");
}

#[test]
fn an_image_name_the_board_cannot_take_fails_before_a_server_is_needed() {
    let home = tempfile::tempdir().unwrap();
    asked(home.path(), DECISION);
    let image = home.path().join("a\"b.png");
    std::fs::write(&image, b"png").unwrap();
    let path = image.to_str().unwrap().to_string();
    let (code, _, err) = answer(
        home.path(),
        "chat",
        &["--choice", "keep", "--image", &path, "--json"],
    );
    assert_eq!(code, 2, "{err}");
    let error: Value = serde_json::from_str(err.trim()).unwrap();
    assert_eq!(error["error"]["code"], "invalid_value");
    assert_eq!(question(home.path())["status"], "open");
}

#[test]
fn a_running_server_records_the_answer_with_the_named_channel() {
    let home = tempfile::tempdir().unwrap();
    asked(home.path(), DECISION);
    let server = Running::start(home.path());
    let (code, out, err) = answer(home.path(), "chat", &["--choice", "keep"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "Answered Q-1: Keep\n");
    assert_eq!(question(home.path())["reply"]["via"], "chat");

    // The first answer stands, and the refusal keeps today's shape and exit code.
    let (code, _, err) = answer(home.path(), "cli", &["--choice", "drop", "--json"]);
    assert_eq!(code, 1);
    let refused: Value = serde_json::from_str(err.trim()).unwrap();
    assert_eq!(refused["error"]["code"], "question_answered");
    assert_eq!(refused["questions"][0]["reply"]["choiceId"], "keep");
    let (code, _, err) = answer(home.path(), "cli", &["--choice", "drop"]);
    assert_eq!(code, 1);
    assert!(err.starts_with("Error: "), "{err}");
    assert!(err.contains("Recorded answer of Q-1: Keep"), "{err}");

    // An unknown question is 3, an unknown choice is 2.
    let (code, _, _) = run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "answer",
            "Q-9",
            "--actor",
            "human",
            "--via",
            "cli",
            "--text",
            "x",
        ],
    );
    assert_eq!(code, 3);
    server.stop();
}

#[test]
fn an_answer_from_the_command_line_runs_what_follows_it_on_the_board() {
    let home = tempfile::tempdir().unwrap();
    asked(home.path(), NOTICE);
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let (code, _, err) = answer(home.path(), "cli", &["--choice", "redo"]);
    assert_eq!(code, 0, "{err}");
    // "Redo" of a notice files a note for the card, which only the board's route does.
    let listed = server
        .get(&format!("/api/projects/{pid}/messages?type=request"))
        .json();
    let note = &listed["messages"][0];
    assert_eq!(note["targetTaskId"], 1, "{listed}");
    assert!(
        note["body"]
            .as_str()
            .unwrap()
            .starts_with("The person asked you to redo what you decided:"),
        "{note}"
    );
    server.stop();
}

#[test]
fn the_pages_route_refuses_to_name_the_channel() {
    let home = tempfile::tempdir().unwrap();
    asked(home.path(), DECISION);
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let body =
        json!({"answers": [{"questionId": "Q-1", "choiceId": "keep"}], "via": "cli"}).to_string();
    let refused = server.write(
        "POST",
        &format!("/api/projects/{pid}/messages/answers"),
        Some(&body),
    );
    assert_eq!(refused.status, 422, "{}", refused.body);
    assert_eq!(refused.code(), "invalid_value");
    assert_eq!(question(home.path())["status"], "open");

    // Without `via` the page records its own channel.
    let body = json!({"answers": [{"questionId": "Q-1", "choiceId": "keep"}]}).to_string();
    let saved = server.write(
        "POST",
        &format!("/api/projects/{pid}/messages/answers"),
        Some(&body),
    );
    assert_eq!(saved.status, 200, "{}", saved.body);
    assert_eq!(question(home.path())["reply"]["via"], "ui");
    server.stop();
}
