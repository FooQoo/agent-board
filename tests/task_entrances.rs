//! The board and the command line create and edit tasks through the same functions, so the same
//! operation gives the same task. Every test uses a temporary data area; servers listen on port 0.

mod common;

use std::path::Path;

use common::{Running, json_error, json_ok, run_cli};
use serde_json::{Value, json};

const BODY: &str = "Do the work.";

/// The whole text the command line gives: the conditions and the planned results in the
/// frontmatter, as the board's parts write them.
const TEXT: &str = "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\nresultPlans:\n  - id: RP-1\n    content: The report\n    condition: When it works\n    final: true\n---\n\nDo the work.\n";

fn run(home: &Path, args: &[&str]) -> Value {
    let mut all = vec!["--project", "Demo"];
    all.extend(args);
    all.push("--json");
    json_ok(home, &all)
}

fn fail(home: &Path, args: &[&str]) -> (i32, String) {
    let mut all = vec!["--project", "Demo"];
    all.extend(args);
    json_error(home, &all)
}

/// Project Demo with epic PLAN and version v1.0.0 listed.
fn fixture() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    let (code, _, err) = run_cli(home.path(), &["project", "create", "Demo"]);
    assert_eq!(code, 0, "{err}");
    run(
        home.path(),
        &["epic", "add", "PLAN", "--name", "Plan", "--actor", "human"],
    );
    run(home.path(), &["version", "add", "v1.0.0"]);
    home
}

fn project_id(home: &Path) -> String {
    json_ok(home, &["project", "ls", "--json"])["projects"][0]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn show(home: &Path, id: i64) -> Value {
    run(home, &["show", &id.to_string()])["task"].clone()
}

fn reasons(task: &Value) -> Vec<String> {
    task["history"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["reason"].as_str().unwrap().to_string())
        .collect()
}

/// What the two creates must agree on.
fn facts(task: &Value) -> Value {
    json!({
        "title": task["title"],
        "taskStatus": task["taskStatus"],
        "epicId": task["epicId"],
        "plannedVersion": task["plannedVersion"],
        "acceptance": task["acceptance"],
        "resultPlans": task["resultPlans"],
        "history": reasons(task),
    })
}

#[test]
fn a_create_from_the_board_and_from_the_command_line_gives_the_same_task() {
    let home = fixture();
    let by_cli = run(
        home.path(),
        &[
            "add",
            "Same work",
            "--assignee",
            "ai",
            "--actor",
            "human",
            &format!("--desc={TEXT}"),
            "--epic",
            "PLAN",
            "--planned-version",
            "v1.0.0",
        ],
    )["task"]["id"]
        .as_i64()
        .unwrap();

    let server = Running::start(home.path());
    let reply = server.write(
        "POST",
        &format!("/api/projects/{}/tasks", project_id(home.path())),
        Some(
            &json!({
                "title": "Same work",
                "assignee": "ai",
                "body": BODY,
                "acceptance": [{"id": "AC-1", "text": "It works.", "done": false}],
                "resultPlans": [{"content": "The report", "condition": "When it works", "final": true}],
                "epicId": "PLAN",
                "plannedVersion": "v1.0.0",
            })
            .to_string(),
        ),
    );
    assert_eq!(reply.status, 201, "{}", reply.body);
    let by_board = reply.json()["task"]["id"].as_i64().unwrap();
    server.stop();

    let cli = show(home.path(), by_cli);
    let board = show(home.path(), by_board);
    assert_eq!(cli["epicId"], "PLAN");
    assert_eq!(cli["plannedVersion"], "v1.0.0");
    // The creation, the epic, and the version, written in one save.
    assert_eq!(reasons(&cli).len(), 3, "{:?}", reasons(&cli));
    assert_eq!(facts(&cli), facts(&board));
}

#[test]
fn a_create_with_a_wrong_epic_or_version_creates_nothing() {
    let home = fixture();
    // Adding the version created its release-notes card.
    let before = run(home.path(), &["ls"])["tasks"].clone();
    for extra in [["--epic", "NOPE"], ["--planned-version", "v9.9.9"]] {
        let mut args = vec![
            "add",
            "Work",
            "--assignee",
            "ai",
            "--actor",
            "human",
            "--backlog",
        ];
        args.extend(extra);
        let (code, _) = fail(home.path(), &args);
        assert_ne!(code, 0, "{extra:?}");
    }
    assert_eq!(run(home.path(), &["ls"])["tasks"], before);
}

#[test]
fn an_edit_sets_the_text_the_epic_and_the_version_in_one_save() {
    let home = fixture();
    let id = run(
        home.path(),
        &[
            "add",
            "Work",
            "--assignee",
            "ai",
            "--actor",
            "ai",
            "--backlog",
            &format!("--desc={TEXT}"),
        ],
    )["task"]["id"]
        .as_i64()
        .unwrap();
    let before = reasons(&show(home.path(), id)).len();
    let edited = run(
        home.path(),
        &[
            "edit",
            &id.to_string(),
            "--title",
            "Renamed work",
            "--epic",
            "PLAN",
            "--planned-version",
            "v1.0.0",
        ],
    );
    assert_eq!(edited["task"]["title"], "Renamed work");
    let task = show(home.path(), id);
    assert_eq!(task["epicId"], "PLAN");
    assert_eq!(task["plannedVersion"], "v1.0.0");
    // One entry for the epic and one for the version; a title edit adds none.
    assert_eq!(reasons(&task).len(), before + 2, "{:?}", reasons(&task));
}

#[test]
fn an_edit_of_a_done_card_that_touches_more_than_the_version_changes_nothing() {
    let home = fixture();
    let done =
        "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: true\n---\n\nDone work.\n";
    let id = run(
        home.path(),
        &[
            "add",
            "Work",
            "--assignee",
            "human",
            "--actor",
            "human",
            &format!("--desc={done}"),
        ],
    )["task"]["id"]
        .as_i64()
        .unwrap();
    run(
        home.path(),
        &["mv", &id.to_string(), "done", "--actor", "human"],
    );
    let (code, _) = fail(
        home.path(),
        &[
            "edit",
            &id.to_string(),
            "--title",
            "Renamed",
            "--planned-version",
            "v1.0.0",
        ],
    );
    assert_ne!(code, 0);
    let task = show(home.path(), id);
    assert_eq!(task["title"], "Work");
    assert!(
        task["plannedVersion"].is_null(),
        "{}",
        task["plannedVersion"]
    );

    // The version alone is still open on a Done card.
    run(
        home.path(),
        &["edit", &id.to_string(), "--planned-version", "v1.0.0"],
    );
    assert_eq!(show(home.path(), id)["plannedVersion"], "v1.0.0");
}
