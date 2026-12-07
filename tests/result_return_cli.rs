//! `result return`: one result from work done off the board, returned to an existing card. A
//! return is a report that changes nothing else unless it asks to finish and the card is ready;
//! then it is the final result and the card completes as usual. A retry returns what was recorded.
//! Runs the real CLI on a temporary data area.

mod common;
#[path = "support/connected_demo.rs"]
mod connected_demo;

use connected_demo::ConnectedDemo;

use serde_json::Value;

const LINK: &str = "https://github.com/example/app/pull/7";

/// Card #1 of Demo: AI, Doing, idle, AC-1 met. `extra` adds more arguments.
fn give_back(home: &ConnectedDemo, project: &str, extra: &[&str]) -> Value {
    home.json_ok(
        &[
            &[
                "--project",
                project,
                "result",
                "return",
                "1",
                "--summary",
                "Fixed the date format",
            ][..],
            extra,
            &["--json"],
        ]
        .concat(),
    )
}

fn finished(home: &ConnectedDemo) -> Value {
    give_back(
        home,
        "Demo",
        &["--checked", "Unit tests pass", "--link", LINK, "--final"],
    )
}

fn show(home: &ConnectedDemo, project: &str) -> Value {
    home.json_ok(&["--project", project, "show", "1", "--json"])["task"].clone()
}

fn count(card: &Value, field: &str) -> usize {
    card[field].as_array().unwrap().len()
}

fn set_conditions(home: &ConnectedDemo, text: &str) {
    let table = home.json_ok(&["--project", "Demo", "progress", "--json"]);
    let path = table["unassigned"][0]["taskPath"].as_str().unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn a_return_without_final_is_a_report_that_changes_nothing_else() {
    let home = ConnectedDemo::new();
    let before = show(&home, "Demo");
    let out = give_back(
        &home,
        "Demo",
        &["--checked", "Unit tests pass", "--link", LINK],
    );
    assert_eq!(out["created"], true);
    assert_eq!(out["outcome"], "report");
    assert_eq!(out["reportOnly"], serde_json::json!(["not_requested"]));
    assert_eq!(out["done"], false);
    assert_eq!(out["title"], "Implement sharing");
    let result = &out["result"];
    assert_eq!(result["kind"], "progress");
    assert!(result["planId"].is_null(), "{result}");
    assert_eq!(result["link"], LINK);
    let summary = result["summary"].as_str().unwrap();
    assert!(summary.starts_with("Fixed the date format"), "{summary}");
    assert!(summary.contains("Checked: Unit tests pass"), "{summary}");

    let after = show(&home, "Demo");
    assert_eq!(after["taskStatus"], before["taskStatus"]);
    assert_eq!(after["agentStatus"], before["agentStatus"]);
    assert_eq!(after["acceptance"], before["acceptance"]);
    assert_eq!(after["resultPlans"], before["resultPlans"]);
    assert_eq!(count(&after, "results"), count(&before, "results") + 1);
    assert_eq!(count(&after, "history"), count(&before, "history") + 1);
    // The same history line as an ordinary result.
    let last = after["history"].as_array().unwrap().last().unwrap();
    assert!(
        last["reason"]
            .as_str()
            .unwrap()
            .starts_with("Recorded progress result v1:"),
        "{last}"
    );
}

#[test]
fn a_ready_card_takes_the_final_result_and_completes() {
    let home = ConnectedDemo::new();
    let out = finished(&home);
    assert_eq!(out["outcome"], "final", "{out}");
    assert_eq!(out["reportOnly"], serde_json::json!([]));
    assert_eq!(out["result"]["kind"], "final");
    assert_eq!(out["done"], true);
    assert_eq!(out["taskStatus"], "done");
    assert_eq!(show(&home, "Demo")["taskStatus"], "done");
}

#[test]
fn a_retry_returns_the_recorded_result_and_adds_nothing() {
    let home = ConnectedDemo::new();
    let first = finished(&home);
    let before = show(&home, "Demo");
    // The answer was lost: the same send again, now on a Done card.
    let again = finished(&home);
    assert_eq!(again["created"], false);
    assert_eq!(again["result"], first["result"]);
    assert_eq!(again["done"], true);
    let after = show(&home, "Demo");
    assert_eq!(count(&after, "results"), count(&before, "results"));
    assert_eq!(count(&after, "history"), count(&before, "history"));

    // An explicit key works the same way for a report.
    let home = ConnectedDemo::new();
    let one = give_back(&home, "Demo", &["--key", "fix-1"]);
    let two = give_back(&home, "Demo", &["--key", "fix-1"]);
    assert_eq!(one["created"], true);
    assert_eq!(two["created"], false);
    assert_eq!(count(&show(&home, "Demo"), "results"), 1);
}

#[test]
fn the_same_key_with_a_different_content_is_refused() {
    let home = ConnectedDemo::new();
    give_back(&home, "Demo", &["--key", "fix-1"]);
    let (_, code) = home.json_error(&[
        "--project",
        "Demo",
        "result",
        "return",
        "1",
        "--summary",
        "Something else",
        "--key",
        "fix-1",
    ]);
    assert_eq!(code, "invalid_value");
    assert_eq!(count(&show(&home, "Demo"), "results"), 1);
}

#[test]
fn a_final_return_without_evidence_is_a_report() {
    let home = ConnectedDemo::new();
    let out = give_back(&home, "Demo", &["--link", LINK, "--final"]);
    assert_eq!(out["outcome"], "report");
    assert_eq!(out["reportOnly"], serde_json::json!(["no_evidence"]));
    assert_eq!(out["done"], false);
    assert_eq!(show(&home, "Demo")["taskStatus"], "doing");
}

#[test]
fn an_unmet_condition_keeps_the_return_a_report_and_files_no_question() {
    let home = ConnectedDemo::new();
    set_conditions(
        &home,
        "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\nhistory: []\n---\n\nBody\n",
    );
    let before = show(&home, "Demo");
    let out = finished(&home);
    assert_eq!(out["outcome"], "report");
    assert_eq!(out["reportOnly"], serde_json::json!(["acceptance_unmet"]));
    let after = show(&home, "Demo");
    assert_eq!(after["acceptance"], before["acceptance"]);
    assert_eq!(after["questionIds"], before["questionIds"]);
    assert_eq!(after["taskStatus"], "doing");
}

#[test]
fn an_undelivered_plan_keeps_the_return_a_report() {
    let home = ConnectedDemo::new();
    set_conditions(
        &home,
        "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: true\nresultPlans:\n  - content: The fix\n    condition: When it is merged\n    final: true\n  - content: A screenshot\n    condition: When the layout is fixed\nhistory: []\n---\n\nBody\n",
    );
    let out = finished(&home);
    assert_eq!(out["reportOnly"], serde_json::json!(["plans_pending"]));
    assert!(out["result"]["planId"].is_null());
    assert_eq!(out["done"], false);
}

#[test]
fn a_running_card_takes_a_report_and_keeps_running() {
    let home = ConnectedDemo::new();
    home.json_ok(&[
        "--project",
        "Demo",
        "state",
        "1",
        "running",
        "--actor",
        "ai",
        "--json",
    ]);
    let out = finished(&home);
    assert_eq!(out["reportOnly"], serde_json::json!(["running"]));
    let after = show(&home, "Demo");
    assert_eq!(after["agentStatus"], "running");
    assert_eq!(after["taskStatus"], "doing");
}

#[test]
fn a_card_waiting_for_an_answer_takes_a_report_and_keeps_waiting() {
    let home = ConnectedDemo::new();
    let asked = home.json_ok(&[
        "--project",
        "Demo",
        "message",
        "ask",
        "--actor",
        "ai",
        "--task",
        "1",
        "--questions-json",
        r##"{"questions":[{"body":"# Which colour?\nFor the header.","choices":[{"id":"blue","label":"Blue"},{"id":"red","label":"Red"}]}]}"##,
        "--no-wait",
        "--kind",
        "decision",
        "--json",
    ]);
    let question = asked["questions"][0]["id"].as_str().unwrap().to_owned();
    let before = show(&home, "Demo");
    let out = finished(&home);
    let reasons = out["reportOnly"].as_array().unwrap();
    assert!(reasons.contains(&Value::from("waiting")), "{out}");
    let after = show(&home, "Demo");
    assert_eq!(after["agentStatus"], before["agentStatus"]);
    assert_eq!(after["questionIds"], before["questionIds"]);
    let message = home.json_ok(&["--project", "Demo", "message", "show", &question, "--json"]);
    assert!(message.to_string().contains("\"open\""), "{message}");
}

#[test]
fn a_done_card_takes_no_new_return() {
    let home = ConnectedDemo::new();
    finished(&home);
    let (_, code) = home.json_error(&[
        "--project",
        "Demo",
        "result",
        "return",
        "1",
        "--summary",
        "Another fix",
    ]);
    assert_eq!(code, "task_is_done");
}

#[test]
fn the_same_number_in_another_project_is_a_different_card() {
    let home = ConnectedDemo::new();
    let (code, _, err) = home.raw(&["project", "create", "Other"]);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = home.raw(&[
        "--project",
        "Other",
        "add",
        "Other card",
        "--assignee",
        "human",
        "--actor",
        "human",
    ]);
    assert_eq!(code, 0, "{err}");
    let demo_before = show(&home, "Demo");
    let out = give_back(&home, "Other", &[]);
    assert_eq!(out["title"], "Other card");
    assert_eq!(count(&show(&home, "Other"), "results"), 1);
    assert_eq!(show(&home, "Demo")["results"], demo_before["results"]);
}
