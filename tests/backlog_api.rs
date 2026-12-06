//! Backlog over HTTP and the CLI: creating a plan in the Backlog and sending it to Todo are
//! different operations. Every test uses a temporary data area; servers listen on port 0.

mod common;

use std::path::Path;

use common::{Running, json_error, json_ok, run_cli};
use serde_json::{Value, json};

/// A description with one acceptance condition: an AI card needs one to leave the Backlog.
const DESC_ARG: &str =
    "--desc=---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n";

fn project_id(home: &Path) -> String {
    json_ok(home, &["project", "ls", "--json"])["projects"][0]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn run(home: &Path, args: &[&str]) -> Value {
    let mut all = vec!["--project", "Demo"];
    all.extend(args);
    all.push("--json");
    json_ok(home, &all)
}

#[test]
fn creating_in_the_backlog_and_sending_to_todo_are_different_operations() {
    let home = tempfile::tempdir().unwrap();
    let (code, _, err) = run_cli(home.path(), &["project", "create", "Demo"]);
    assert_eq!(code, 0, "{err}");

    // A plan-only request: the agent creates in the Backlog. An execute request: in Todo.
    let plan = run(
        home.path(),
        &[
            "add",
            "Plan",
            "--assignee",
            "ai",
            "--actor",
            "ai",
            DESC_ARG,
            "--backlog",
        ],
    );
    assert_eq!(plan["task"]["taskStatus"], "backlog");
    let execute = run(
        home.path(),
        &["add", "Run", "--assignee", "ai", "--actor", "ai", DESC_ARG],
    );
    assert_eq!(execute["task"]["taskStatus"], "todo");

    // The agent cannot start it from the Backlog: only a send leaves it.
    let (code, name) = json_error(
        home.path(),
        &[
            "--project",
            "Demo",
            "mv",
            "1",
            "doing",
            "--actor",
            "ai",
            "--reason",
            "go",
            "--json",
        ],
    );
    assert_eq!((code, name.as_str()), (1, "task_in_backlog"));

    // The agent sends it when the user told it to, and the history says so.
    let sent = run(
        home.path(),
        &[
            "mv",
            "1",
            "todo",
            "--actor",
            "ai",
            "--reason",
            "The user said to start it",
        ],
    );
    assert_eq!(sent["task"]["taskStatus"], "todo");
    let history = sent["task"]["history"].as_array().unwrap();
    let reason = history.last().unwrap()["reason"].as_str().unwrap();
    assert!(
        reason.contains("An agent sent the task to Todo."),
        "{reason}"
    );
    assert!(reason.contains("The user said to start it"), "{reason}");
}

#[test]
fn mv_to_todo_warns_about_an_open_question_until_the_person_forces_it() {
    let home = tempfile::tempdir().unwrap();
    let (code, _, err) = run_cli(home.path(), &["project", "create", "Demo"]);
    assert_eq!(code, 0, "{err}");
    run(
        home.path(),
        &[
            "add",
            "Plan",
            "--assignee",
            "ai",
            "--actor",
            "ai",
            DESC_ARG,
            "--backlog",
        ],
    );
    let (code, _, err) = run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "ask",
            "--no-wait",
            "--kind",
            "decision",
            "--actor",
            "ai",
            "--task",
            "1",
            "--questions-json",
            r#"{"questions":[{"body":"Which?"}]}"#,
        ],
    );
    assert_eq!(code, 0, "{err}");

    let (code, name) = json_error(
        home.path(),
        &[
            "--project",
            "Demo",
            "mv",
            "1",
            "todo",
            "--actor",
            "human",
            "--json",
        ],
    );
    assert_eq!((code, name.as_str()), (1, "send_with_open_questions"));
    // An agent cannot confirm the warning.
    let (code, name) = json_error(
        home.path(),
        &[
            "--project",
            "Demo",
            "mv",
            "1",
            "todo",
            "--actor",
            "ai",
            "--force",
            "--reason",
            "go",
            "--json",
        ],
    );
    assert_eq!((code, name.as_str()), (1, "human_only"));
    let moved = run(
        home.path(),
        &["mv", "1", "todo", "--actor", "human", "--force"],
    );
    assert_eq!(moved["task"]["taskStatus"], "todo");
}

#[test]
fn the_api_sends_a_card_and_the_cards_of_an_epic_with_the_warning_for_open_questions() {
    let home = tempfile::tempdir().unwrap();
    let (code, _, err) = run_cli(home.path(), &["project", "create", "Demo"]);
    assert_eq!(code, 0, "{err}");
    run(
        home.path(),
        &["epic", "add", "PLAN", "--name", "Plan", "--actor", "ai"],
    );
    for title in ["A", "B", "C"] {
        run(
            home.path(),
            &[
                "add",
                title,
                "--assignee",
                "ai",
                "--actor",
                "ai",
                DESC_ARG,
                "--backlog",
                "--epic",
                "PLAN",
            ],
        );
    }
    // A fourth card has no epic: it is sent alone.
    run(
        home.path(),
        &[
            "add",
            "D",
            "--assignee",
            "ai",
            "--actor",
            "ai",
            DESC_ARG,
            "--backlog",
        ],
    );
    let (code, _, err) = run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "ask",
            "--actor",
            "ai",
            "--task",
            "2",
            "--questions-json",
            r#"{"questions":[{"body":"Which?"}]}"#,
            "--no-wait",
            "--kind",
            "decision",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let base = format!("/api/projects/{pid}");

    // The first card has no question: sent. A bad body is refused.
    let reply = server.write("POST", &format!("{base}/tasks/4/send"), Some("{}"));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.json()["task"]["taskStatus"], "todo");
    assert_eq!(reply.json()["changed"], true);
    // Card 1 belongs to the epic but goes alone, so the open question of card 2 does not stop it.
    let with_epic = server.write("POST", &format!("{base}/tasks/1/send"), Some("{}"));
    assert_eq!(with_epic.status, 200, "{}", with_epic.body);
    assert_eq!(with_epic.json()["sent"], json!([1]));
    // Card 2 has the open question: warned about it until `ack`.
    let warned_card = server.write("POST", &format!("{base}/tasks/2/send"), Some("{}"));
    assert_eq!(warned_card.status, 409, "{}", warned_card.body);
    assert_eq!(warned_card.code(), "send_with_open_questions");
    let again = server.write("POST", &format!("{base}/tasks/4/send"), Some("{}"));
    assert_eq!(again.json()["changed"], false, "a retry changes nothing");
    let bad = server.write("POST", &format!("{base}/tasks/2/send"), Some(r#"{"x":1}"#));
    assert_eq!(bad.status, 400, "{}", bad.body);

    // The epic send names the open question and sends nothing until `ack`.
    let warned = server.write("POST", &format!("{base}/epics/PLAN/send"), Some("{}"));
    assert_eq!(warned.status, 409, "{}", warned.body);
    assert_eq!(warned.code(), "send_with_open_questions");
    let one = server.write(
        "POST",
        &format!("{base}/epics/PLAN/send"),
        Some(&json!({"taskIds": [3]}).to_string()),
    );
    assert_eq!(one.status, 200, "{}", one.body);
    assert_eq!(one.json()["sent"], json!([3]));
    let all = server.write(
        "POST",
        &format!("{base}/epics/PLAN/send"),
        Some(r#"{"ack":true}"#),
    );
    assert_eq!(all.status, 200, "{}", all.body);
    assert_eq!(all.json()["sent"], json!([2]));
    server.stop();
}
