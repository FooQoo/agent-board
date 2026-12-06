//! The progress table: which tasks an agent can pick up, in what order, and
//! how an epic's waves list is stored in its EPIC.md. Runs the real CLI on
//! a temporary data area.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use board_core::business::store::frontmatter;
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};

fn run_cli(home: &Path, args: &[&str]) -> assert_cmd::assert::Assert {
    let mut command = Command::cargo_bin("agboard").unwrap();
    command.env_remove("AGBOARD_CONNECTION_SECRET");
    if let Some(secret) = common::fixture_project_arg(args)
        .and_then(|project| common::try_connect_default_agent(home, project))
    {
        command.env("AGBOARD_CONNECTION_SECRET", secret);
    }
    command
        .env("AGBOARD_AUTOSTART", "0")
        .env("AGBOARD_OPEN_BROWSER", "0")
        .env("AGBOARD_WATCH", "poll")
        .env("AGBOARD_HOME", home)
        .env("TZ", "UTC")
        .current_dir(home)
        .args(args)
        .assert()
}

fn ok_json(assert: assert_cmd::assert::Assert) -> Value {
    serde_json::from_slice(&assert.success().get_output().stdout).unwrap()
}

fn ok(assert: assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.success().get_output().stdout.clone()).unwrap()
}

/// A data area with project "Demo" bound to a folder of its own, and epic ALPHA.
fn demo() -> TempDir {
    let home = tempdir().unwrap();
    let folder = home.path().join("work");
    fs::create_dir_all(&folder).unwrap();
    let folder = folder.display().to_string();
    ok(run_cli(
        home.path(),
        &["project", "create", "Demo", "--folder", &folder],
    ));
    ok(run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "epic",
            "add",
            "ALPHA",
            "--name",
            "Alpha epic",
            "--actor",
            "ai",
        ],
    ));
    home
}

/// One open condition, which an AI card needs to enter Todo.
const CONDITION: &str =
    "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\nWork.\n";

fn add(home: &Path, title: &str, epic: Option<&str>) -> i64 {
    let desc = format!("--desc={CONDITION}");
    let mut args = vec![
        "--project",
        "Demo",
        "add",
        title,
        "--assignee",
        "ai",
        "--actor",
        "human",
        &desc,
        "--json",
    ];
    if let Some(epic) = epic {
        args.extend(["--epic", epic]);
    }
    ok_json(run_cli(home, &args))["task"]["id"]
        .as_i64()
        .unwrap()
}

fn progress(home: &Path) -> Value {
    ok_json(run_cli(home, &["--project", "Demo", "progress", "--json"]))
}

fn epic_task_ids(table: &Value, epic: &str) -> Vec<i64> {
    table["epics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == epic)
        .map(|e| {
            e["tasks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["id"].as_i64().unwrap())
                .collect()
        })
        .unwrap_or_default()
}

fn document_path(home: &Path) -> PathBuf {
    let table = progress(home);
    PathBuf::from(table["epics"][0]["documentPath"].as_str().unwrap())
}

#[test]
fn waves_are_read_and_written_in_the_frontmatter_without_touching_the_body_or_other_keys() {
    let text = "---\nacceptance: []\nowner: team\nwaves:\n- 3\n- 1, 2\n---\n\nBody line\n";
    assert_eq!(
        frontmatter::waves_of(text).unwrap(),
        vec![vec![3], vec![1, 2]]
    );
    assert!(frontmatter::waves_of("Plain body\n").unwrap().is_empty());
    // Quoted strings and unquoted commas read the same.
    let quoted = "---\nwaves: [1, \"2,3\"]\n---\n";
    assert_eq!(
        frontmatter::waves_of(quoted).unwrap(),
        vec![vec![1], vec![2, 3]]
    );
    // A flat list is one task per wave.
    let flat = "---\nwaves: [3, 1, 2]\n---\n";
    assert_eq!(
        frontmatter::waves_of(flat).unwrap(),
        vec![vec![3], vec![1], vec![2]]
    );
    // The flow style and the block style read the same.
    let flow = "---\nwaves: [59, 60, 65, 61]\n---\n";
    assert_eq!(
        frontmatter::waves_of(flow).unwrap(),
        vec![vec![59], vec![60], vec![65], vec![61]]
    );
    let block = "---\nwaves:\n  - 59\n  - 60\n  - 65\n  - 61\n---\n";
    assert_eq!(
        frontmatter::waves_of(block).unwrap(),
        frontmatter::waves_of(flow).unwrap()
    );
    // Nested lists are not accepted.
    assert!(frontmatter::waves_of("---\nwaves: [[1], [2]]\n---\n").is_err());

    let written = frontmatter::compose_waves(text, &[vec![1], vec![3, 2]]).unwrap();
    assert!(written.contains("owner: team"));
    assert!(written.ends_with("\n---\n\nBody line\n"));
    assert!(written.contains("3,2"));
    assert_eq!(
        frontmatter::waves_of(&written).unwrap(),
        vec![vec![1], vec![3, 2]]
    );

    let cleared = frontmatter::compose_waves(&written, &[]).unwrap();
    assert!(!cleared.contains("waves"));
    assert!(cleared.contains("owner: team"));
}

#[test]
fn a_priority_key_is_an_ordinary_unknown_key() {
    let text = "---\npriority: [3, 1]\n---\n\nBody\n";
    assert!(frontmatter::waves_of(text).unwrap().is_empty());
    let written = frontmatter::compose_waves(text, &[vec![1]]).unwrap();
    assert!(written.contains("priority") && written.contains("waves"));
}

#[test]
fn a_waves_list_with_repeats_or_bad_entries_is_refused_and_a_stored_bad_one_is_reported() {
    assert!(frontmatter::compose_waves("", &[vec![2, 2]]).is_err());
    assert!(frontmatter::compose_waves("", &[vec![1], vec![1]]).is_err());
    assert!(frontmatter::compose_waves("", &[vec![0]]).is_err());
    assert!(frontmatter::compose_waves("", &[vec![-4]]).is_err());
    // Empty waves are dropped on write.
    let dropped = frontmatter::compose_waves("", &[vec![], vec![5]]).unwrap();
    assert_eq!(frontmatter::waves_of(&dropped).unwrap(), vec![vec![5]]);
    assert!(frontmatter::waves_of("---\nwaves: nope\n---\n").is_err());
    assert!(frontmatter::waves_of("---\nwaves: [1, \"x\"]\n---\n").is_err());
    assert!(frontmatter::waves_of("---\nwaves: [1, \"1,2\"]\n---\n").is_err());
    assert!(frontmatter::waves_of("---\nwaves: [1, \"\"]\n---\n").is_err());
}

#[test]
fn the_progress_table_orders_epics_by_id_and_tasks_by_waves_then_creation() {
    let home = demo();
    let first = add(home.path(), "first", Some("ALPHA"));
    let second = add(home.path(), "second", Some("ALPHA"));
    let third = add(home.path(), "third", Some("ALPHA"));
    let loose = add(home.path(), "loose", None);
    ok(run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "epic",
            "edit",
            "ALPHA",
            "--waves",
            &third.to_string(),
            &first.to_string(),
        ],
    ));

    let table = progress(home.path());
    assert_eq!(epic_task_ids(&table, "ALPHA"), vec![third, first, second]);
    assert_eq!(table["unassigned"][0]["id"], loose);
    assert!(
        table["epics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| !e["tasks"].as_array().unwrap().is_empty())
    );
}

#[test]
fn epics_without_listed_tasks_are_left_out_and_done_and_pending_tasks_are_not_listed() {
    let home = demo();
    ok(run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "epic",
            "add",
            "BETA",
            "--name",
            "Beta",
            "--actor",
            "ai",
        ],
    ));
    let kept = add(home.path(), "kept", Some("ALPHA"));
    let waiting = add(home.path(), "waiting", Some("ALPHA"));
    let finished = add(home.path(), "finished", Some("ALPHA"));
    let _beta = add(home.path(), "beta task", Some("BETA"));

    ok(run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "mv",
            &waiting.to_string(),
            "doing",
            "--actor",
            "ai",
            "--reason",
            "start",
        ],
    ));
    ok(run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "ask",
            "--actor",
            "ai",
            "--task",
            &waiting.to_string(),
            "--questions-json",
            r#"{"questions":[{"body":"Proceed?","choices":[{"id":"y","label":"Yes"},{"id":"n","label":"No"}]}]}"#,
            "--no-wait",
            "--kind",
            "decision",
        ],
    ));
    ok(run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "mv",
            &finished.to_string(),
            "done",
            "--actor",
            "human",
            "--reason",
            "done",
        ],
    ));

    let table = progress(home.path());
    let alpha = epic_task_ids(&table, "ALPHA");
    assert_eq!(alpha, vec![kept]);
    let ids: Vec<&str> = table["epics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["ALPHA", "BETA"]);
    assert!(table["unassigned"].as_array().unwrap().is_empty());
}

#[test]
fn a_pending_task_returns_to_the_table_once_it_is_idle_again() {
    let home = demo();
    let _server = common::Running::start(home.path());
    let task = add(home.path(), "asks", Some("ALPHA"));
    ok(run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "mv",
            &task.to_string(),
            "doing",
            "--actor",
            "ai",
            "--reason",
            "start",
        ],
    ));
    ok(run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "ask",
            "--actor",
            "ai",
            "--task",
            &task.to_string(),
            "--questions-json",
            r#"{"questions":[{"body":"Proceed?","choices":[{"id":"y","label":"Yes"},{"id":"n","label":"No"}]}]}"#,
            "--no-wait",
            "--kind",
            "decision",
        ],
    ));
    assert!(epic_task_ids(&progress(home.path()), "ALPHA").is_empty());
    ok(run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "answer",
            "Q-1",
            "--actor",
            "human",
            "--via",
            "chat",
            "--choice",
            "y",
        ],
    ));
    assert_eq!(epic_task_ids(&progress(home.path()), "ALPHA"), vec![task]);
}

#[test]
fn the_json_has_paths_and_counts_but_no_body_or_history() {
    let home = demo();
    let task = add(home.path(), "shape", Some("ALPHA"));
    let table = progress(home.path());
    for key in [
        "project",
        "fetchedAt",
        "version",
        "cursor",
        "epics",
        "unassigned",
    ] {
        assert!(table.get(key).is_some(), "missing {key}");
    }
    let listed = &table["epics"][0]["tasks"][0];
    assert_eq!(listed["id"], task);
    assert_eq!(listed["acceptance"], json!({"done": 0, "total": 1}));
    for forbidden in ["body", "description", "history", "attachments", "evidence"] {
        assert!(listed.get(forbidden).is_none(), "task carries {forbidden}");
        assert!(
            table["epics"][0].get(forbidden).is_none(),
            "epic carries {forbidden}"
        );
    }
    assert!(Path::new(listed["taskPath"].as_str().unwrap()).exists());
    assert!(document_path(home.path()).exists());
}

#[test]
fn epic_edit_stores_the_order_without_the_body_drops_tasks_that_left_and_refuses_repeats() {
    let home = demo();
    let kept = add(home.path(), "kept", Some("ALPHA"));
    let gone = add(home.path(), "gone", Some("ALPHA"));
    ok(run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "epic",
            "edit",
            "ALPHA",
            "--document",
            "# Document\n\nKeep this text.\n",
        ],
    ));
    ok(run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "epic",
            "edit",
            "ALPHA",
            "--waves",
            &gone.to_string(),
            &kept.to_string(),
            "99",
        ],
    ));
    ok(run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "edit",
            &gone.to_string(),
            "--clear-epic",
        ],
    ));

    let stored = fs::read_to_string(document_path(home.path())).unwrap();
    assert!(stored.contains("Keep this text."));
    // 99 belongs to no task and is dropped on save. The task that left keeps its place
    // in the stored order, but the table no longer shows it.
    assert_eq!(
        frontmatter::waves_of(&stored).unwrap(),
        vec![vec![gone], vec![kept]]
    );
    assert_eq!(epic_task_ids(&progress(home.path()), "ALPHA"), vec![kept]);

    let refused = run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "epic",
            "edit",
            "ALPHA",
            "--waves",
            "5,5",
            "--json",
        ],
    )
    .failure()
    .code(2)
    .get_output()
    .stderr
    .clone();
    assert!(String::from_utf8(refused).unwrap().contains("waves"));
}

#[test]
fn the_human_table_lists_each_epic_and_the_unassigned_tasks() {
    let home = demo();
    add(home.path(), "inside", Some("ALPHA"));
    add(home.path(), "outside", None);
    let text = ok(run_cli(home.path(), &["--project", "Demo", "progress"]));
    assert!(text.contains("ALPHA Alpha epic"));
    assert!(!text.contains("epic (acceptance"));
    assert!(text.contains("#1 inside [ai, todo, idle] acceptance 0/1"));
    assert!(text.contains("Unassigned"));
    assert!(text.contains("#2 outside"));
}

#[test]
fn an_archived_task_is_never_listed() {
    use board_core::business::store::FileStore;
    let home = demo();
    let task = add(home.path(), "to archive", Some("ALPHA"));
    let kept = add(home.path(), "still open", Some("ALPHA"));
    ok(run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "mv",
            &task.to_string(),
            "done",
            "--actor",
            "human",
            "--reason",
            "done",
        ],
    ));

    let store = FileStore::open(&home.path().join("shared"));
    let project = store
        .projects()
        .unwrap()
        .into_iter()
        .find(|p| p.name == "Demo")
        .unwrap();
    store
        .archive_task(&project.id, task, chrono::Utc::now())
        .unwrap();

    assert_eq!(epic_task_ids(&progress(home.path()), "ALPHA"), vec![kept]);
}
