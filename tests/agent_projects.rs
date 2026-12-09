//! The hook and the commands act on exactly the project they were told to, by a name that
//! is resolved to an ID once. These tests run the real binary, a real server
//! and a temporary data area.

mod common;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::Value;
use tempfile::tempdir;

fn bin() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_agboard"));
    command
        .env("AGBOARD_AUTOSTART", "0")
        .env("AGBOARD_OPEN_BROWSER", "0");
    command
}

fn run_cli(home: &Path, project: &str, args: &[&str]) -> Output {
    bin()
        .env("AGBOARD_WATCH", "poll")
        .env("AGBOARD_HOME", home)
        .env("TZ", "UTC")
        .args(["--project", project])
        .args(args)
        .output()
        .unwrap()
}

fn run_cli_as_default_agent(home: &Path, project: &str, args: &[&str]) -> Output {
    let secret = common::connect_default_agent(home, project);
    bin()
        .env("AGBOARD_WATCH", "poll")
        .env("AGBOARD_HOME", home)
        .env("AGBOARD_CONNECTION_SECRET", secret)
        .env("TZ", "UTC")
        .args(["--project", project])
        .args(args)
        .output()
        .unwrap()
}

fn run_cli_in(home: &Path, cwd: &Path, args: &[&str]) -> Output {
    bin()
        .env("AGBOARD_WATCH", "poll")
        .env("AGBOARD_HOME", home)
        .env("TZ", "UTC")
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap()
}

fn ok(output: &Output) {
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn add_task(home: &Path, project: &str, title: &str) {
    ok(&run_cli(
        home,
        project,
        &[
            "add",
            title,
            "--assignee",
            "ai",
            "--actor",
            "human",
            "--desc=---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n",
        ],
    ));
}

/// Every file below `dir` with its bytes, sorted: the state a read must not change.
fn tree_of(dir: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&next) else {
            continue;
        };
        for entry in entries.map(Result::unwrap) {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if entry
                .file_name()
                .to_string_lossy()
                .starts_with(board_core::brand::DB_FILE)
            {
                // A process that opens the database may checkpoint the log another left.
                continue;
            } else {
                found.push((path.clone(), std::fs::read(&path).unwrap()));
            }
        }
    }
    found.sort();
    found
}

fn snapshot(home: &Path, project: &str) -> Value {
    let output = run_cli(home, project, &["snapshot", "--json"]);
    ok(&output);
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Runs `agboard [--project NAME] hook --agent AGENT` with `input` on stdin.
fn hook(home: &Path, project: Option<&str>, agent: &str, input: &str) -> Output {
    hook_in(home, project, agent, input, None)
}

fn hook_in(
    home: &Path,
    project: Option<&str>,
    agent: &str,
    input: &str,
    cwd: Option<&Path>,
) -> Output {
    let mut command = bin();
    command
        .env("AGBOARD_WATCH", "poll")
        .env("AGBOARD_HOME", home);
    command.env("TZ", "UTC");
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    if let Some(project) = project {
        command.args(["--project", project]);
    }
    let mut child = command
        .args(["hook", "--agent", agent])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn context(output: &Output) -> String {
    assert!(output.status.success());
    let parsed: Value = serde_json::from_slice(&output.stdout).unwrap();
    parsed["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap()
        .to_string()
}

fn error_code(context: &str) -> String {
    let body = context
        .strip_prefix("AGBOARD_ERROR\n")
        .unwrap_or_else(|| panic!("not a hook error: {context}"))
        .lines()
        .next()
        .unwrap();
    let parsed: Value = serde_json::from_str(body).unwrap();
    parsed["code"].as_str().unwrap().to_string()
}

const SESSION_START: &str = r#"{"hook_event_name":"SessionStart"}"#;
fn two_projects(home: &Path) {
    for (project, title) in [("Alpha", "Alpha secret"), ("Beta", "Beta secret")] {
        ok(&run_cli(home, project, &["init"]));
        add_task(home, project, title);
        ok(&run_cli_as_default_agent(
            home,
            project,
            &["mv", "1", "doing", "--actor", "ai", "--reason", "Start"],
        ));
        ok(&run_cli_as_default_agent(
            home,
            project,
            &[
                "state",
                "1",
                "running",
                "--actor",
                "ai",
                "--reason",
                &format!("{project} reason"),
            ],
        ));
    }
}

// --- hook ---

#[test]
fn the_hook_passes_only_the_named_projects_progress_table() {
    let home = tempdir().unwrap();
    // Both projects have a task #1, so a mix-up would be visible.
    ok(&run_cli(home.path(), "Alpha", &["init"]));
    ok(&run_cli(home.path(), "Beta", &["init"]));
    for (project, title) in [("Alpha", "Alpha secret"), ("Beta", "Beta secret")] {
        add_task(home.path(), project, title);
        ok(&run_cli_as_default_agent(
            home.path(),
            project,
            &[
                "mv",
                "1",
                "doing",
                "--actor",
                "ai",
                "--reason",
                &format!("{project} started"),
            ],
        ));
        ok(&run_cli_as_default_agent(
            home.path(),
            project,
            &[
                "message",
                "ask",
                "--actor",
                "ai",
                "--task",
                "1",
                "--questions-json",
                &common::decision_json(&format!("{project} needs a decision")),
                "--no-wait",
                "--kind",
                "decision",
            ],
        ));
    }
    let before = tree_of(&home.path().join("shared"));
    for (project, other, agent) in [("Alpha", "Beta", "claude"), ("Beta", "Alpha", "codex")] {
        let output = hook(home.path(), Some(project), agent, SESSION_START);
        assert!(output.stderr.is_empty());
        let context = context(&output);
        let body = context.strip_prefix("AGBOARD_PROGRESS\n").unwrap();
        let passed: Value = serde_json::from_str(body).unwrap();
        assert_eq!(passed["project"]["name"], project);
        assert!(passed["unassigned"].as_array().unwrap().is_empty());
        assert!(passed.get("tasks").is_none());
        assert!(!context.contains("needs a decision"));
        assert!(!context.contains("started"));
        assert!(!context.contains(other), "{other} leaked into {project}");
    }
    assert_eq!(before, tree_of(&home.path().join("shared")));
}

#[test]
fn a_hook_without_a_usable_target_reports_runtime_error_and_changes_nothing() {
    let home = tempdir().unwrap();
    two_projects(home.path());
    let shared = home.path().join("shared");
    let before = tree_of(&shared);

    // No binding in the process cwd: silence, not a guess or the only project.
    let output = hook(home.path(), None, "claude", SESSION_START);
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
    // An unknown name.
    let output = hook(home.path(), Some("Nowhere"), "claude", SESSION_START);
    assert_eq!(error_code(&context(&output)), "project_not_found");
    // A name that is not a valid project name.
    let output = hook(home.path(), Some("  "), "codex", SESSION_START);
    assert_eq!(error_code(&context(&output)), "invalid_value");
    // An error is data for the agent, never a snapshot.
    assert!(
        !context(&hook(home.path(), Some("Nowhere"), "codex", SESSION_START))
            .contains("AGBOARD_PROGRESS")
    );
    let unbound = hook(home.path(), None, "codex", SESSION_START);
    assert!(unbound.stdout.is_empty());
    assert_eq!(before, tree_of(&shared));

    // No data area at all: nothing is created.
    let empty = tempdir().unwrap();
    let output = hook(empty.path(), Some("Alpha"), "claude", SESSION_START);
    assert_eq!(error_code(&context(&output)), "project_not_found");
    assert!(!empty.path().join("shared").exists());

    // Events the agent does not use produce no output, even without a target.
    let output = hook(
        home.path(),
        None,
        "claude",
        r#"{"hook_event_name":"UserPromptSubmit"}"#,
    );
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
}

#[test]
fn a_renamed_project_needs_its_new_name_and_a_recreated_one_is_a_new_project() {
    let home = tempdir().unwrap();
    two_projects(home.path());
    let original = snapshot(home.path(), "Alpha");
    ok(&run_cli(
        home.path(),
        "Alpha",
        &["project", "rename", "Gamma"],
    ));

    // The old name no longer names anything, so the hook says so; it does not
    // fall back to another project.
    let output = hook(home.path(), Some("Alpha"), "claude", SESSION_START);
    assert_eq!(error_code(&context(&output)), "project_not_found");
    let body = context(&hook(home.path(), Some("Gamma"), "claude", SESSION_START));
    let renamed: Value =
        serde_json::from_str(body.strip_prefix("AGBOARD_PROGRESS\n").unwrap()).unwrap();
    assert_eq!(renamed["project"]["id"], original["project"]["id"]);
    assert_eq!(renamed["project"]["name"], "Gamma");

    // Creating the old name again gives another project, not the old one.
    ok(&run_cli(home.path(), "Alpha", &["init"]));
    let again = context(&hook(home.path(), Some("Alpha"), "claude", SESSION_START));
    let again: Value =
        serde_json::from_str(again.strip_prefix("AGBOARD_PROGRESS\n").unwrap()).unwrap();
    assert_ne!(again["project"]["id"], original["project"]["id"]);
    assert_eq!(again["unassigned"].as_array().unwrap().len(), 0);
}

#[test]
fn progress_uses_the_nearest_bound_ancestor_and_explicit_project_overrides_it() {
    let home = tempdir().unwrap();
    let folders = tempdir().unwrap();
    let root = folders.path().join("root");
    let nested = root.join("nested");
    let deeper = nested.join("deeper");
    std::fs::create_dir_all(&deeper).unwrap();

    ok(&run_cli_in(
        home.path(),
        &root,
        &["project", "create", "Alpha"],
    ));
    ok(&run_cli_in(
        home.path(),
        &nested,
        &["project", "create", "Beta"],
    ));
    add_task(home.path(), "Alpha", "Root task");
    add_task(home.path(), "Beta", "Nested task");

    let nearest = run_cli_in(home.path(), &deeper, &["progress", "--json"]);
    ok(&nearest);
    let nearest: Value = serde_json::from_slice(&nearest.stdout).unwrap();
    assert_eq!(nearest["project"]["name"], "Beta");
    assert_eq!(nearest["unassigned"][0]["title"], "Nested task");

    let explicit = run_cli_in(
        home.path(),
        &deeper,
        &["--project", "Alpha", "progress", "--json"],
    );
    ok(&explicit);
    let explicit: Value = serde_json::from_slice(&explicit.stdout).unwrap();
    assert_eq!(explicit["project"]["name"], "Alpha");
    assert_eq!(explicit["unassigned"][0]["title"], "Root task");
}

#[test]
fn progress_does_not_guess_from_an_unbound_folder_or_fall_through_a_stale_nearest_binding() {
    let home = tempdir().unwrap();
    let folders = tempdir().unwrap();
    let root = folders.path().join("root");
    let nested = root.join("nested");
    std::fs::create_dir_all(&nested).unwrap();
    ok(&run_cli_in(
        home.path(),
        &root,
        &["project", "create", "Alpha"],
    ));

    let unbound = run_cli_in(home.path(), folders.path(), &["progress"]);
    assert!(!unbound.status.success());
    assert!(String::from_utf8_lossy(&unbound.stderr).contains("this folder is not bound"));

    // Existing read commands still require an explicit project.
    let still_explicit = run_cli_in(home.path(), &root, &["show", "1", "--json"]);
    assert!(!still_explicit.status.success());
    assert!(String::from_utf8_lossy(&still_explicit.stderr).contains("--project NAME is required"));

    ok(&run_cli_in(
        home.path(),
        &nested,
        &["project", "create", "Beta"],
    ));
    let projects = run_cli_in(home.path(), &root, &["project", "ls", "--json"]);
    ok(&projects);
    let projects: Value = serde_json::from_slice(&projects.stdout).unwrap();
    let beta_id = projects["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|project| project["name"] == "Beta")
        .unwrap()["id"]
        .as_str()
        .unwrap();
    std::fs::remove_dir_all(home.path().join("shared/projects").join(beta_id)).unwrap();

    let stale = run_cli_in(home.path(), &nested, &["progress"]);
    assert!(!stale.status.success());
    assert!(
        String::from_utf8_lossy(&stale.stderr)
            .contains("project bound to this folder no longer exists"),
        "{}",
        String::from_utf8_lossy(&stale.stderr)
    );

    let input = format!(
        r#"{{"hook_event_name":"SessionStart","cwd":{}}}"#,
        serde_json::to_string(nested.to_str().unwrap()).unwrap()
    );
    let stale_hook = hook_in(home.path(), None, "codex", &input, Some(&root));
    assert_eq!(
        error_code(&context(&stale_hook)),
        "bound_project_missing",
        "a missing nearest binding must not fall through to Alpha"
    );
}

#[test]
fn hook_uses_cwd_binding_and_emits_the_same_read_only_progress_snapshot() {
    let home = tempdir().unwrap();
    let folders = tempdir().unwrap();
    let root = folders.path().join("root");
    let nested = root.join("nested");
    let deeper = nested.join("deeper");
    std::fs::create_dir_all(&deeper).unwrap();
    ok(&run_cli_in(
        home.path(),
        &root,
        &["project", "create", "Alpha"],
    ));
    ok(&run_cli_in(
        home.path(),
        &nested,
        &["project", "create", "Beta"],
    ));
    add_task(home.path(), "Alpha", "Root task");
    add_task(home.path(), "Beta", "Nested task");

    let before = tree_of(home.path());
    let input = format!(
        r#"{{"hook_event_name":"SessionStart","cwd":{}}}"#,
        serde_json::to_string(deeper.to_str().unwrap()).unwrap()
    );
    let output = hook_in(home.path(), None, "codex", &input, Some(folders.path()));
    let passed_context = context(&output);
    let hook =
        serde_json::from_str::<Value>(passed_context.strip_prefix("AGBOARD_PROGRESS\n").unwrap())
            .unwrap();
    assert_eq!(hook["project"]["name"], "Beta");
    assert_eq!(hook["unassigned"][0]["title"], "Nested task");
    assert!(hook.get("sessionId").is_none());

    // When a client omits cwd, the process cwd is used.
    let fallback = hook_in(home.path(), None, "codex", SESSION_START, Some(&deeper));
    let fallback = context(&fallback);
    let fallback: Value =
        serde_json::from_str(fallback.strip_prefix("AGBOARD_PROGRESS\n").unwrap()).unwrap();
    assert_eq!(fallback["project"]["name"], "Beta");

    let progress = run_cli_in(home.path(), &deeper, &["progress", "--json"]);
    ok(&progress);
    let mut progress: Value = serde_json::from_slice(&progress.stdout).unwrap();
    progress.as_object_mut().unwrap().remove("fetchedAt");
    let mut hook_without_time = hook;
    hook_without_time
        .as_object_mut()
        .unwrap()
        .remove("fetchedAt");
    assert_eq!(hook_without_time, progress);
    assert_eq!(before, tree_of(home.path()));
}

#[test]
fn hook_explicit_project_overrides_cwd_binding_and_missing_binding_is_an_error() {
    let home = tempdir().unwrap();
    let folders = tempdir().unwrap();
    let root = folders.path().join("root");
    let unbound = folders.path().join("unbound");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&unbound).unwrap();
    ok(&run_cli_in(
        home.path(),
        &root,
        &["project", "create", "Alpha"],
    ));
    add_task(home.path(), "Alpha", "Bound task");
    ok(&run_cli(home.path(), "Beta", &["init"]));
    // The unbound directory stays unregistered; Beta is used only as the
    // explicit override in the first request below.
    add_task(home.path(), "Beta", "Explicit task");

    // An explicit project has precedence over both cwd and an input cwd.
    let input = format!(
        r#"{{"hook_event_name":"SessionStart","cwd":{}}}"#,
        serde_json::to_string(root.to_str().unwrap()).unwrap()
    );
    let body = context(&hook_in(
        home.path(),
        Some("Beta"),
        "claude",
        &input,
        Some(&unbound),
    ));
    let progress: Value =
        serde_json::from_str(body.strip_prefix("AGBOARD_PROGRESS\n").unwrap()).unwrap();
    assert_eq!(progress["project"]["name"], "Beta");
    assert_eq!(progress["unassigned"][0]["title"], "Explicit task");

    // Without --project, the unbound folder is silent; an unknown project is an error.
    let output = hook_in(home.path(), None, "claude", SESSION_START, Some(&unbound));
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
    let output = hook_in(
        home.path(),
        Some("Nowhere"),
        "claude",
        SESSION_START,
        Some(&unbound),
    );
    assert_eq!(error_code(&context(&output)), "project_not_found");
}

#[test]
fn hook_treats_cwd_as_a_path_and_never_interpolates_it_as_shell_text() {
    let home = tempdir().unwrap();
    let folders = tempdir().unwrap();
    let marker = folders.path().join("injected");
    let hostile = folders.path().join("repo-$(touch injected)");
    std::fs::create_dir_all(&hostile).unwrap();
    ok(&run_cli_in(
        home.path(),
        &hostile,
        &["project", "create", "Literal path"],
    ));

    let input = format!(
        r#"{{"hook_event_name":"SessionStart","cwd":{}}}"#,
        serde_json::to_string(hostile.to_str().unwrap()).unwrap()
    );
    let output = hook_in(home.path(), None, "codex", &input, Some(folders.path()));
    let body = context(&output);
    let progress: Value =
        serde_json::from_str(body.strip_prefix("AGBOARD_PROGRESS\n").unwrap()).unwrap();
    assert_eq!(progress["project"]["name"], "Literal path");
    assert!(!marker.exists());
}
