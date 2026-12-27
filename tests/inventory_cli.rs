//! Planned tasks registered in one call (`add --batch`), the inventory in one call
//! (`inventory`), and the hook's reminder to take stock about every 30 minutes.

mod common;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;
use tempfile::tempdir;

fn write(dir: &Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path.to_str().unwrap().to_string()
}

fn ok(home: &Path, args: &[&str]) -> Value {
    common::json_ok(home, &[&["--json"], args].concat())
}

fn tasks(home: &Path) -> Vec<Value> {
    ok(home, &["--project", "Demo", "ls"])["tasks"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn task(home: &Path, id: i64) -> Value {
    tasks(home)
        .into_iter()
        .find(|t| t["id"] == id)
        .unwrap_or_else(|| panic!("no task #{id}"))
}

fn demo(home: &Path) {
    let (code, _, err) = common::run_cli(home, &["project", "create", "Demo"]);
    assert_eq!(code, 0, "{err}");
}

const PLANNED: &str = r#"{"tasks": [
  {"title": "Write the setup guide", "acceptance": ["The guide covers macOS and Linux."], "description": "Steps first."},
  {"title": "Fix the login bug", "acceptance": ["Login works on Safari."], "assignee": "human", "backlog": true}
]}"#;

#[test]
fn planned_tasks_are_created_in_order_with_their_conditions() {
    let home = tempdir().unwrap();
    demo(home.path());
    let file = write(home.path(), "tasks.json", PLANNED);
    let created = ok(
        home.path(),
        &[
            "--project",
            "Demo",
            "add",
            "--batch",
            &file,
            "--actor",
            "ai",
        ],
    );
    let created = created["tasks"].as_array().unwrap();
    assert_eq!(created.len(), 2);
    assert_eq!(created[0]["title"], "Write the setup guide");
    assert_eq!(created[0]["taskStatus"], "todo");
    assert_eq!(
        created[0]["acceptance"][0]["text"],
        "The guide covers macOS and Linux."
    );
    assert_eq!(created[1]["taskStatus"], "backlog");
    assert_eq!(created[1]["assignee"], "human");
}

#[test]
fn a_batch_that_is_not_a_list_of_tasks_writes_nothing() {
    let home = tempdir().unwrap();
    demo(home.path());
    let file = write(home.path(), "bad.json", r#"[{"title": "A", "unknown": 1}]"#);
    let (_, code) = common::json_error(
        home.path(),
        &[
            "--project",
            "Demo",
            "add",
            "--batch",
            &file,
            "--actor",
            "ai",
        ],
    );
    assert_eq!(code, "invalid_value");
    assert!(tasks(home.path()).is_empty());
}

#[test]
fn an_inventory_moves_reports_and_notes_many_tasks_in_one_call() {
    let home = tempdir().unwrap();
    demo(home.path());
    let file = write(home.path(), "tasks.json", PLANNED);
    ok(
        home.path(),
        &[
            "--project",
            "Demo",
            "add",
            "--batch",
            &file,
            "--actor",
            "ai",
        ],
    );
    ok(
        home.path(),
        &["--project", "Demo", "mv", "1", "doing", "--actor", "ai"],
    );
    ok(
        home.path(),
        &[
            "--project",
            "Demo",
            "state",
            "1",
            "running",
            "--actor",
            "ai",
        ],
    );
    let updates = write(
        home.path(),
        "inventory.json",
        r#"{"items": [
          {"id": 1, "state": "idle", "lane": "done", "history": "The guide is merged."},
          {"id": 2, "title": "Fix the Safari login bug", "history": "Reproduced on Safari 18."}
        ]}"#,
    );
    let result = ok(
        home.path(),
        &[
            "--project",
            "Demo",
            "inventory",
            "--file",
            &updates,
            "--actor",
            "human",
        ],
    );
    assert_eq!(result["applied"], serde_json::json!([1, 2]));
    assert_eq!(task(home.path(), 1)["taskStatus"], "done");
    let second = task(home.path(), 2);
    assert_eq!(second["title"], "Fix the Safari login bug");
    assert_eq!(second["taskStatus"], "backlog");
}

#[test]
fn an_inventory_naming_a_missing_task_writes_nothing() {
    let home = tempdir().unwrap();
    demo(home.path());
    let file = write(home.path(), "tasks.json", PLANNED);
    ok(
        home.path(),
        &[
            "--project",
            "Demo",
            "add",
            "--batch",
            &file,
            "--actor",
            "ai",
        ],
    );
    let updates = write(
        home.path(),
        "inventory.json",
        r#"[{"id": 1, "title": "Changed"}, {"id": 99, "history": "No such task."}]"#,
    );
    let (_, code) = common::json_error(
        home.path(),
        &["--project", "Demo", "inventory", "--file", &updates],
    );
    assert_eq!(code, "task_not_found");
    assert_eq!(task(home.path(), 1)["title"], "Write the setup guide");
}

fn hook(home: &Path, folder: &Path) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_agboard"))
        .env("AGBOARD_AUTOSTART", "0")
        .env("AGBOARD_OPEN_BROWSER", "0")
        .env("AGBOARD_HOME", home)
        .current_dir(folder)
        .args(["hook", "--agent", "claude"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let input = serde_json::json!({
        "hook_event_name": "PostToolUse",
        "cwd": folder.to_str().unwrap(),
        "session_id": "inventory-test",
    });
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    String::from_utf8(out.stdout).unwrap()
}

/// Moves the project's last inventory back by `seconds`, as if that much time had passed.
fn age_inventory(home: &Path, seconds: i64) {
    let db = rusqlite::Connection::open(home.join("agboard.db")).unwrap();
    let changed = db
        .execute(
            "UPDATE app_hook_sessions SET seen_at = seen_at - ?1 WHERE key LIKE 'inventory:%'",
            [seconds],
        )
        .unwrap();
    assert_eq!(changed, 1);
}

#[test]
fn the_hook_asks_for_an_inventory_after_30_minutes_without_blocking() {
    let home = tempdir().unwrap();
    let folders = tempdir().unwrap();
    let folder = std::fs::canonicalize(folders.path()).unwrap();
    let (code, _, err) = {
        let out = Command::new(env!("CARGO_BIN_EXE_agboard"))
            .env("AGBOARD_AUTOSTART", "0")
            .env("AGBOARD_HOME", home.path())
            .current_dir(&folder)
            .args(["project", "create", "Demo"])
            .output()
            .unwrap();
        (
            out.status.code(),
            String::new(),
            String::from_utf8(out.stderr).unwrap(),
        )
    };
    assert_eq!(code, Some(0), "{err}");
    let file = write(home.path(), "tasks.json", PLANNED);
    ok(
        home.path(),
        &[
            "--project",
            "Demo",
            "add",
            "--batch",
            &file,
            "--actor",
            "ai",
        ],
    );
    ok(
        home.path(),
        &["--project", "Demo", "mv", "1", "doing", "--actor", "ai"],
    );

    // The first sighting starts the clock, and a second call within the interval says nothing new.
    assert!(!hook(home.path(), &folder).contains("AGBOARD_INVENTORY"));
    assert!(!hook(home.path(), &folder).contains("AGBOARD_INVENTORY"));

    age_inventory(home.path(), 31 * 60);
    let output = hook(home.path(), &folder);
    let parsed: Value = serde_json::from_str(&output).unwrap();
    assert!(
        parsed.get("decision").is_none(),
        "the reminder never blocks"
    );
    let context = parsed["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(context.contains("AGBOARD_INVENTORY"), "{context}");
    assert!(context.contains("- #1 Write the setup guide"));
    // Asked once per interval.
    assert!(!hook(home.path(), &folder).contains("AGBOARD_INVENTORY"));
}
