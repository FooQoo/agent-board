//! The CLI on the shared files: the first project creates the folder,
//! `workspace --json`, and the content-version cursor. Each test runs the real binary against a temporary data area.

use std::path::Path;

use assert_cmd::Command;
use serde_json::Value;

fn run_cli(home: &Path) -> Command {
    let mut cmd = Command::cargo_bin("agboard").unwrap();
    cmd.env("AGBOARD_AUTOSTART", "0")
        .env("AGBOARD_OPEN_BROWSER", "0");
    cmd.env("AGBOARD_WATCH", "poll")
        .env("AGBOARD_HOME", home)
        .env("TZ", "UTC")
        .current_dir(home);
    cmd
}

fn json(home: &Path, args: &[&str]) -> Value {
    let out = run_cli(home).args(args).assert().success();
    serde_json::from_slice(&out.get_output().stdout).unwrap()
}

/// A data area with one project named "Demo"; returns its ID.
fn demo(home: &Path) -> String {
    run_cli(home)
        .args(["project", "create", "Demo"])
        .assert()
        .success();
    json(home, &["project", "ls", "--json"])["projects"][0]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn the_first_project_creates_the_shared_folder() {
    let home = tempfile::tempdir().unwrap();
    let id = demo(home.path());

    let shared = home.path().join("shared");
    assert_eq!(
        serde_json::from_str::<Value>(
            &std::fs::read_to_string(shared.join("workspace.json")).unwrap()
        )
        .unwrap(),
        serde_json::json!({"format": "agboard-files", "formatVersion": 1})
    );
    let project = shared.join("projects").join(&id);
    assert!(project.join("project.json").is_file());
    assert!(project.join("README.md").is_file());
    assert!(project.join("tasks").is_dir());
}

#[test]
fn workspace_json_names_the_project_id_the_folder_and_the_readme() {
    let home = tempfile::tempdir().unwrap();
    let id = demo(home.path());

    let workspace = json(home.path(), &["--project", "Demo", "workspace", "--json"]);
    assert_eq!(workspace["projectId"], id);
    let folder = Path::new(workspace["folder"].as_str().unwrap());
    assert!(folder.is_absolute(), "{folder:?}");
    assert!(folder.join("project.json").is_file());
    let readme = Path::new(workspace["readme"].as_str().unwrap());
    assert!(readme.is_absolute() && readme.is_file(), "{readme:?}");
}

#[test]
fn a_cursor_names_the_project_and_the_content_version() {
    let home = tempfile::tempdir().unwrap();
    let id = demo(home.path());
    let before = json(home.path(), &["--project", "Demo", "snapshot", "--json"]);
    let cursor = before["cursor"].as_str().unwrap().to_string();
    assert_eq!(
        cursor,
        format!("f1:{id}:{}", before["version"].as_str().unwrap())
    );
}

#[test]
fn init_empties_the_named_project_and_keeps_its_id_name_and_task_number() {
    let home = tempfile::tempdir().unwrap();
    let id = demo(home.path());
    let body = "---\nacceptance:\n  - id: AC-1\n    text: Works.\n    done: false\n---\n\nWork.\n";
    run_cli(home.path())
        .args([
            "--project",
            "Demo",
            "add",
            "First",
            "--assignee",
            "ai",
            "--actor",
            "human",
            &format!("--desc={body}"),
        ])
        .assert()
        .success();
    // An existing project is replaced only after a person says yes; with --json
    // the confirmation is refused and nothing changes.
    run_cli(home.path())
        .args(["--project", "Demo", "--json", "init"])
        .assert()
        .code(1)
        .stderr(predicates::str::contains("confirmation_required"));
    assert_eq!(
        json(home.path(), &["--project", "Demo", "ls", "--json"])["tasks"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // The confirmed replacement itself is the store's reset: the same ID and
    // name, no tasks, and the task number is kept.
    let files = board_core::business::store::FileStore::open(&home.path().join("shared"));
    let project = files.project_by_name("Demo").unwrap();
    assert_eq!(project.id.to_string(), id);
    assert!(files.reset_project(&project.id).unwrap().changed);
    let listed = json(home.path(), &["project", "ls", "--json"]);
    assert_eq!(listed["projects"][0]["id"], id);
    assert_eq!(listed["projects"][0]["name"], "Demo");
    let snapshot = json(home.path(), &["--project", "Demo", "snapshot", "--json"]);
    assert_eq!(snapshot["tasks"], serde_json::json!([]));
    assert_eq!(snapshot["nextTaskId"], 2);
}
