//! `agboard message ack`: the agent that works the card acknowledges a note sent to it. The note
//! becomes acknowledged, the card gets one history line, and any other session is refused.

mod common;

use std::path::Path;

use board_core::business::store::FileStore;
use chrono::Utc;
use common::{connect_default_agent, demo_project, json_ok, run_cli, run_cli_with_connection};
use serde_json::Value;

fn store(home: &Path) -> FileStore {
    FileStore::open(&home.join("shared"))
}

fn history_len(home: &Path) -> usize {
    let s = store(home);
    let project = s.project_by_name("Demo").unwrap().id;
    s.task(&project, 1).unwrap().history.len()
}

/// A connected session of a second agent of the project.
fn other_agent_secret(home: &Path) -> String {
    let s = store(home);
    let project = s.project_by_name("Demo").unwrap().id;
    let now = Utc::now();
    let other = s
        .register_agent(
            &project,
            "Screen",
            board_core::business::store::AgentRoles::NONE,
            None,
            now,
        )
        .unwrap()
        .id;
    s.open_board_connection(&project, &other, "other-agent", "other:1", now)
        .unwrap()
        .secret
}

fn send(home: &Path, extra: &[&str]) -> Value {
    let mut args = vec![
        "--json",
        "--project",
        "Demo",
        "message",
        "send",
        "--actor",
        "human",
    ];
    args.extend_from_slice(extra);
    json_ok(home, &args)
}

fn ack(home: &Path, secret: Option<&str>, id: &str) -> (i32, Value, Value) {
    let args = [
        "--json",
        "--project",
        "Demo",
        "message",
        "ack",
        id,
        "--actor",
        "ai",
    ];
    let (code, out, err) = match secret {
        Some(secret) => run_cli_with_connection(home, secret, &args),
        None => run_cli(home, &args),
    };
    let parse = |text: &str| serde_json::from_str(text).unwrap_or(Value::Null);
    (code, parse(&out), parse(&err))
}

#[test]
fn the_assignee_acknowledges_a_note_and_the_card_gets_one_history_line() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    demo_project(home);
    let sent = send(home, &["--task", "1", "--text", "Use the new API."]);
    let id = sent["request"]["id"].as_str().unwrap().to_owned();
    let before = history_len(home);

    // Another agent, and a session with no connection, are refused and change nothing.
    let other = other_agent_secret(home);
    let (code, _, err) = ack(home, Some(&other), &id);
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (1, Some("not_assignee"))
    );
    let (code, _, err) = ack(home, None, &id);
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (1, Some("not_connected"))
    );
    assert_eq!(history_len(home), before);
    let shown = json_ok(
        home,
        &["--json", "--project", "Demo", "message", "show", &id],
    );
    assert_eq!(shown["request"]["delivery"]["state"], "pending");

    // The card's agent acknowledges it.
    let secret = connect_default_agent(home, "Demo");
    let (code, out, err) = ack(home, Some(&secret), &id);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out["changed"], true);
    assert_eq!(out["request"]["delivery"]["state"], "acknowledged");
    assert_eq!(out["request"]["status"], "accepted");
    assert_eq!(history_len(home), before + 1);
    let s = store(home);
    let project = s.project_by_name("Demo").unwrap().id;
    let last = s.task(&project, 1).unwrap().history.pop().unwrap();
    assert!(
        last.reason.contains(&id) && last.reason.contains("Use the new API."),
        "{}",
        last.reason
    );

    // Again: nothing changes and no second line is written.
    let (code, out, _) = ack(home, Some(&secret), &id);
    assert_eq!((code, &out["changed"]), (0, &Value::Bool(false)));
    assert_eq!(history_len(home), before + 1);
}

#[test]
fn only_a_note_that_is_not_withdrawn_can_be_acknowledged() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    demo_project(home);
    let secret = connect_default_agent(home, "Demo");
    let plain = send(home, &["--text", "No card."])["request"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (code, _, err) = ack(home, Some(&secret), &plain);
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (2, Some("invalid_value"))
    );

    let note = send(home, &["--task", "1", "--text", "Changed my mind."])["request"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    json_ok(
        home,
        &[
            "--json",
            "--project",
            "Demo",
            "message",
            "withdraw",
            &note,
            "--actor",
            "human",
        ],
    );
    let (code, _, err) = ack(home, Some(&secret), &note);
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (1, Some("request_withdrawn"))
    );

    let (code, _, _) = ack(home, Some(&secret), "Q-99");
    assert_eq!(code, 3);
    // A person does not acknowledge.
    let (code, _, _) = run_cli(
        home,
        &[
            "--project",
            "Demo",
            "message",
            "ack",
            &note,
            "--actor",
            "human",
        ],
    );
    assert_eq!(code, 2);
}

#[test]
fn only_the_cards_agent_accepts_a_note_to_the_card() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    demo_project(home);
    let id = send(home, &["--task", "1", "--text", "Use the new API."])["request"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let accept = |secret: &str| {
        let (code, _, err) = run_cli_with_connection(
            home,
            secret,
            &[
                "--json",
                "--project",
                "Demo",
                "message",
                "accept",
                &id,
                "--actor",
                "ai",
            ],
        );
        let err: Value = serde_json::from_str(&err).unwrap_or(Value::Null);
        (code, err["error"]["code"].as_str().map(str::to_owned))
    };

    // Another agent's session cannot take in the note in place of the card's agent.
    let other = other_agent_secret(home);
    assert_eq!(accept(&other), (1, Some("not_assignee".to_owned())));
    let shown = json_ok(
        home,
        &["--json", "--project", "Demo", "message", "show", &id],
    );
    assert_eq!(shown["request"]["status"], "open");

    let secret = connect_default_agent(home, "Demo");
    assert_eq!(accept(&secret), (0, None));
}

#[test]
fn a_note_whose_card_was_deleted_can_still_be_accepted() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    demo_project(home);
    let id = send(home, &["--task", "1", "--text", "Use the new API."])["request"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let s = store(home);
    let project = s.project_by_name("Demo").unwrap().id;
    s.delete_task(
        &project,
        1,
        board_core::business::tasks::DeleteScope::Confirmed,
    )
    .unwrap();

    let secret = connect_default_agent(home, "Demo");
    let (code, _, err) = run_cli_with_connection(
        home,
        &secret,
        &[
            "--json",
            "--project",
            "Demo",
            "message",
            "accept",
            &id,
            "--actor",
            "ai",
        ],
    );
    assert_eq!(code, 0, "{err}");
}
