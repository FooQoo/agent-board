//! `message ask --urgent --reason`: in sleep mode the question is not held. It opens as an
//! ordinary question that carries the reason; without the flag nothing changes.

mod common;
#[path = "support/connected_demo.rs"]
mod connected_demo;

use connected_demo::ConnectedDemo;
use serde_json::{Value, json};

fn run(home: &ConnectedDemo, args: &[&str]) -> Value {
    let mut all = vec!["--project", "Demo"];
    all.extend_from_slice(args);
    all.push("--json");
    home.json_ok(&all)
}

fn ask_args<'a>(questions: &'a str, extra: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![
        "message",
        "ask",
        "--actor",
        "ai",
        "--task",
        "1",
        "--no-wait",
        "--kind",
        "decision",
        "--questions-json",
        questions,
    ];
    args.extend_from_slice(extra);
    args
}

fn ask(home: &ConnectedDemo, extra: &[&str]) -> Value {
    let questions = json!({"questions": [{"body": "Delete the old rows?", "choices": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}]}]}).to_string();
    run(home, &ask_args(&questions, extra))
}

#[test]
fn an_urgent_ask_in_sleep_mode_opens_with_its_reason_and_the_task_waits() {
    let home = ConnectedDemo::new();
    run(&home, &["mode", "sleep"]);
    let held = ask(&home, &[]);
    assert_eq!(held["type"], "held");
    let urgent = ask(&home, &["--urgent", "--reason", "Deletes data for good."]);
    assert_ne!(urgent["type"], "held", "{urgent}");
    let shown = run(&home, &["message", "show", "Q-2"]);
    assert_eq!(shown["question"]["status"], "open", "{shown}");
    assert_eq!(shown["question"]["urgent"], "Deletes data for good.");
    let ordinary = run(&home, &["message", "show", "Q-1"]);
    assert_eq!(ordinary["question"]["status"], "held");
    assert!(ordinary["question"]["urgent"].is_null());
    let open = run(&home, &["message", "ls"]);
    assert_eq!(open["messages"].as_array().unwrap().len(), 1, "{open}");
    assert_eq!(open["messages"][0]["id"], "Q-2");
    let task = run(&home, &["show", "1"]);
    assert_eq!(task["task"]["awaitingAnswer"], true, "{task}");
    assert!(
        task.to_string()
            .contains("Asked an urgent question (Q-2). Reason: Deletes data for good."),
        "{task}"
    );
}

#[test]
fn outside_sleep_mode_urgent_is_an_ordinary_question() {
    let home = ConnectedDemo::new();
    let asked = ask(&home, &["--urgent", "--reason", "Blocked."]);
    assert_ne!(asked["type"], "held", "{asked}");
    let shown = run(&home, &["message", "show", "Q-1"]);
    assert_eq!(shown["question"]["status"], "open");
}

#[test]
fn urgent_and_reason_need_each_other_and_the_reason_cannot_be_blank() {
    let home = ConnectedDemo::new();
    run(&home, &["mode", "sleep"]);
    let questions = json!({"questions": [{"body": "Delete?", "choices": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}]}]}).to_string();
    for extra in [
        vec!["--urgent"],
        vec!["--reason", "Blocked."],
        vec!["--urgent", "--reason", "  "],
    ] {
        let mut args = vec!["--project", "Demo"];
        args.extend(ask_args(&questions, &extra));
        let (code, _, err) = home.raw(&args);
        assert_ne!(code, 0, "{extra:?}");
        assert!(err.contains("reason") || err.contains("urgent"), "{err}");
    }
    // Nothing was registered.
    let listed = run(&home, &["message", "ls", "--status", "all"]);
    assert_eq!(listed["messages"].as_array().unwrap().len(), 0);
}
