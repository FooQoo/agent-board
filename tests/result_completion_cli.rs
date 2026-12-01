//! What `result add --final` reports about the planned results still to deliver: the
//! `remainingPlans` of the JSON output and the closing line of the human output. A card completes
//! when its final result is recorded and every planned result is delivered. Runs the real CLI on a
//! temporary data area.

mod common;
#[path = "support/connected_demo.rs"]
mod connected_demo;

use connected_demo::ConnectedDemo;

use common::run_cli;
use serde_json::{Value, json};
use std::path::Path;

/// One condition and no plan: the card gets the default final plan when it enters Todo.
const NO_PLAN: &str = "---\nacceptance:\n  - id: AC-1\n    text: The report is complete\n    done: true\n---\n\nBody.\n";

/// The final plan comes first (RP-1), then one intermediate plan (RP-2).
const WITH_INTERMEDIATE: &str = "---\nacceptance:\n  - id: AC-1\n    text: The report is complete\n    done: true\nresultPlans:\n  - content: The finished report\n    condition: When every condition is met\n    final: true\n  - content: A screenshot of the layout\n    condition: When the layout is fixed\n---\n\nBody.\n";

fn add_task(home: &Path, desc: &str) {
    let file = home.join("desc.md");
    std::fs::write(&file, desc).unwrap();
    let (code, _, err) = run_cli(
        home,
        &[
            "--project",
            "Demo",
            "add",
            "Task",
            "--assignee",
            "ai",
            "--actor",
            "human",
            "--desc-file",
            file.to_str().unwrap(),
        ],
    );
    assert_eq!(code, 0, "{err}");
}

fn setup(desc: &str) -> ConnectedDemo {
    let home = ConnectedDemo::new();
    add_task(home.path(), desc);
    home
}

fn result_json(home: &ConnectedDemo, rest: &[&str]) -> Value {
    home.json_ok(
        &[
            &["--project", "Demo", "result", "add", "2"][..],
            rest,
            &["--actor", "ai", "--json"],
        ]
        .concat(),
    )
}

fn plan_ids(output: &Value) -> Vec<String> {
    output["remainingPlans"]
        .as_array()
        .unwrap()
        .iter()
        .map(|plan| plan["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_final_result_with_only_the_default_final_plan_leaves_nothing_to_deliver() {
    let home = setup(NO_PLAN);
    let out = result_json(&home, &["--final", "--summary", "Shipped"]);
    assert_eq!(out["created"], true);
    assert_eq!(out["result"]["kind"], "final");
    // `--final` alone delivers the final plan the card was given.
    assert_eq!(out["result"]["planId"], "RP-1");
    assert_eq!(out["remainingPlans"], json!([]));
}

#[test]
fn a_final_result_names_the_intermediate_plans_that_are_still_undelivered() {
    let home = setup(WITH_INTERMEDIATE);
    let out = result_json(&home, &["--final", "--summary", "Shipped"]);
    assert_eq!(out["result"]["kind"], "final");
    assert_eq!(out["result"]["planId"], "RP-1");
    assert_eq!(plan_ids(&out), vec!["RP-2".to_owned()]);
    let plan = &out["remainingPlans"][0];
    assert_eq!(plan["content"], "A screenshot of the layout");
    assert_eq!(plan["condition"], "When the layout is fixed");
    assert_eq!(plan["final"], false);

    // Delivering the rest empties the list.
    let rest = result_json(&home, &["--plan", "RP-2", "--summary", "Layout capture"]);
    assert_eq!(rest["remainingPlans"], json!([]));
}

#[test]
fn the_human_output_says_which_plans_are_still_to_deliver() {
    let home = setup(WITH_INTERMEDIATE);
    let (code, out, err) = home.raw(&[
        "--project",
        "Demo",
        "result",
        "add",
        "2",
        "--final",
        "--summary",
        "Shipped",
        "--actor",
        "ai",
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("Still to deliver: RP-2."),
        "the line is missing: {out}"
    );
    assert!(
        out.contains("The task completes when every planned result is delivered."),
        "{out}"
    );
}

#[test]
fn the_human_output_has_no_such_line_when_nothing_is_left() {
    let home = setup(NO_PLAN);
    let (code, out, err) = home.raw(&[
        "--project",
        "Demo",
        "result",
        "add",
        "2",
        "--final",
        "--summary",
        "Shipped",
        "--actor",
        "ai",
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(!out.contains("Still to deliver"), "{out}");
}
