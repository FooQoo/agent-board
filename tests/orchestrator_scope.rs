//! What an approved orchestrator may do over HTTP and through `agboard orchestrate`: a default-deny
//! table, checked by listing every route the server mounts.

mod common;

use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use board_core::business::store::{ApprovedVia, FileStore};
use board_core::domain::ProjectId;
use chrono::Utc;
use common::{Running, connect_default_agent, demo_project, run_cli};

/// The stand-in chat: each line is run as arguments of the real CLI; `WAIT` pauses until `$GO`
/// appears.
const CHAT: &str = r#"#!/bin/sh
AGBOARD_BIN="$1"
LINES="$2"
while IFS= read -r line; do
  if [ "$line" = "WAIT" ]; then
    i=0
    while [ ! -f "$GO" ] && [ $i -lt 600 ]; do sleep 0.05; i=$((i+1)); done
    rm -f "$GO"
    continue
  fi
  eval "\"$AGBOARD_BIN\" $line" 2>&1
  echo "EXIT:$?"
done < "$LINES"
"#;

/// The check of approval that a chat runs no work of the board, read from the store's data area.
fn board_work(
    store: &board_core::business::store::FileStore,
) -> impl Fn(&[(u32, String)]) -> Result<bool, board_core::error::CliError> {
    let shared = store.shared_dir().to_path_buf();
    move |processes| board_core::system::runs::runs_board_work(&shared, processes)
}

fn spawn_chat(home: &Path, lines: &[&str], go: &Path) -> Child {
    let dir = home.join("chat");
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("claude");
    std::fs::write(&script, CHAT).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let list = dir.join("lines.txt");
    let text: String = lines
        .iter()
        .map(|line| match *line {
            "WAIT" => "WAIT\n".to_string(),
            line => format!("--project Demo {line}\n"),
        })
        .collect();
    std::fs::write(&list, text).unwrap();
    Command::new("sh")
        .arg(&script)
        .arg(env!("CARGO_BIN_EXE_agboard"))
        .arg(&list)
        .env("GO", go)
        .env("AGBOARD_AUTOSTART", "0")
        .env("AGBOARD_OPEN_BROWSER", "0")
        .env("AGBOARD_WATCH", "poll")
        .env("AGBOARD_HOME", home)
        .env_remove("AGBOARD_CONNECTION_SECRET")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .current_dir(home)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap()
}

fn exits(child: Child) -> Vec<(i32, String)> {
    let output = child.wait_with_output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let mut results = Vec::new();
    let mut printed = String::new();
    for line in text.lines() {
        match line.strip_prefix("EXIT:") {
            Some(code) => results.push((code.parse().unwrap(), std::mem::take(&mut printed))),
            None => {
                printed.push_str(line);
                printed.push('\n');
            }
        }
    }
    results
}

fn store_of(home: &Path) -> (FileStore, ProjectId) {
    let store = FileStore::open(&home.join("shared"));
    let project = store.project_by_name("Demo").unwrap().id;
    (store, project)
}

/// An orchestrator whose chat is this very test process, so the sweep that ends the connections
/// of gone chats leaves it alone. Returns its secret.
fn approved_live(home: &Path) -> String {
    use board_core::business::decisions::record::{Approval, ApprovalKind};
    use board_core::foundation::process::fingerprint_of;
    use sha2::{Digest, Sha256};
    let secret = "orch_0123456789abcdef0123456789abcdef0123456789abcdef";
    let digest: String = Sha256::digest(secret.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let me = std::process::id();
    let fingerprint = fingerprint_of(me);
    let (store, project) = store_of(home);
    let approval = Approval {
        kind: ApprovalKind::Orchestrator,
        tool: "claude-code".into(),
        working_folder: "a-folder".into(),
        session_label: format!("claude-code {me}"),
        session_key: format!("claude-code:{me}:abcd"),
        process_pid: me,
        process_fingerprint: fingerprint.clone(),
        secret_digest: digest,
        chain: vec![fingerprint],
        phrase: "amber-birch-cedar".into(),
        refused: None,
        report: None,
    };
    let filed = store
        .file_orchestrator_request(&project, approval, Utc::now())
        .unwrap();
    store
        .approve_orchestrator(
            &project,
            &filed.question.id,
            ApprovedVia::Local,
            Utc::now(),
            &board_work(&store),
        )
        .unwrap();
    secret.to_string()
}

const ORCH: &str = "X-Agboard-Orchestrator";

fn with_secret(secret: &str) -> Vec<(String, String)> {
    vec![(ORCH.to_string(), secret.to_string())]
}

/// Every `(METHOD, path)` the server mounts, read from the route tables in the source.
fn mounted_routes() -> BTreeSet<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src/server"),
        &mut files,
    );
    let mut found = BTreeSet::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        // Test modules mount nothing of the product.
        let text = text.split("#[cfg(test)]").next().unwrap();
        let mut rest = text;
        while let Some(at) = rest.find(".route(") {
            let after = &rest[at + ".route(".len()..];
            let mut depth = 1;
            let mut end = after.len();
            for (i, c) in after.char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            end = i;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let call = &after[..end];
            rest = &after[end.min(after.len())..];
            let Some(open) = call.find('"') else { continue };
            let Some(close) = call[open + 1..].find('"') else {
                continue;
            };
            let path = &call[open + 1..open + 1 + close];
            if !path.starts_with("/api/") {
                continue;
            }
            let handlers = &call[open + close + 2..];
            for method in ["get", "post", "put", "patch", "delete"] {
                let needle = format!("{method}(");
                let mut from = 0;
                while let Some(i) = handlers[from..].find(&needle) {
                    let start = from + i;
                    let before = handlers[..start].chars().last();
                    if before.is_none_or(|c| !(c.is_alphanumeric() || c == '_')) {
                        found.insert((method.to_uppercase(), path.to_string()));
                    }
                    from = start + needle.len();
                }
            }
        }
    }
    found
}

/// The routes an orchestrator may use, written out here independently of the server's table.
const EXPECTED: &[(&str, &str)] = &[
    ("POST", "/api/projects/{project_id}/tasks/{id}/run"),
    ("POST", "/api/projects/{project_id}/tasks/{id}/run/stop"),
    ("DELETE", "/api/projects/{project_id}/tasks/{id}"),
    ("PUT", "/api/projects/{project_id}/tasks/{id}/agent"),
    ("POST", "/api/projects/{project_id}/tasks/send"),
    ("POST", "/api/projects/{project_id}/tasks/{id}/send"),
    ("POST", "/api/projects/{project_id}/epics/{epic_id}/run"),
    ("POST", "/api/projects/{project_id}/epics/{epic_id}/send"),
    ("POST", "/api/projects/{project_id}/messages/requests"),
    ("POST", "/api/projects/{project_id}/tasks/{id}/move"),
    ("POST", "/api/projects/{project_id}/tasks/{id}/reorder"),
    ("POST", "/api/projects/{project_id}/tasks/{id}/agent-status"),
];

#[test]
fn every_mounted_write_route_is_allowed_to_an_orchestrator_or_refused() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let secret = approved_live(home.path());
    let (_store, project) = store_of(home.path());
    let server = Running::start(home.path());

    let routes = mounted_routes();
    assert!(
        routes.len() > 60,
        "the route scan found {} routes",
        routes.len()
    );
    let mut allowed = BTreeSet::new();
    for (method, pattern) in routes.iter().filter(|(m, _)| m != "GET") {
        // The command line's own notice is open to everyone and changes nothing.
        if pattern == "/api/notify" {
            continue;
        }
        let path = pattern
            .replace("{project_id}", project.as_str())
            .replace("{epic_id}", "E-999")
            .replace("{agent_id}", "A-999")
            .replace("{device_id}", "dev_none")
            .replace("{connection_id}", "C-none")
            .replace("{question_id}", "Q-999")
            .replace("{message_id}", "Q-999")
            .replace("{summary_id}", "none")
            .replace("{work_id}", "999")
            .replace("{result_id}", "999")
            .replace("{condition}", "1")
            .replace("{attachment_id}", "none")
            .replace("{id}", "999");
        let reply = server.request(
            method,
            &path,
            Some("{}"),
            &with_secret(&secret),
            Some("application/json"),
        );
        let refused =
            reply.status == 403 && reply.body.contains("not available to an orchestrator");
        if !refused {
            allowed.insert((method.clone(), pattern.clone()));
        }
    }
    let expected: BTreeSet<(String, String)> = EXPECTED
        .iter()
        .map(|(m, p)| (m.to_string(), p.to_string()))
        .collect();
    assert_eq!(
        allowed, expected,
        "the allowed routes are exactly the table"
    );
    // What an orchestrator must never reach is among the mounted routes and refused.
    for forbidden in [
        ("PUT", "/api/preferences"),
        ("PUT", "/api/notification-settings"),
        ("POST", "/api/projects/{project_id}/agents"),
        ("PATCH", "/api/projects/{project_id}/agents/{agent_id}"),
        ("DELETE", "/api/projects/{project_id}/agents/{agent_id}"),
        ("POST", "/api/projects/{project_id}/messages/answers"),
        ("POST", "/api/monitor-connections/transports/ngrok/start"),
        ("DELETE", "/api/monitor-connections/token"),
        (
            "POST",
            "/api/projects/{project_id}/orchestrators/requests/{question_id}/approve",
        ),
        (
            "DELETE",
            "/api/projects/{project_id}/orchestrators/{connection_id}",
        ),
    ] {
        let key = (forbidden.0.to_string(), forbidden.1.to_string());
        assert!(routes.contains(&key), "{key:?} is not mounted");
        assert!(!allowed.contains(&key), "{key:?} must be refused");
    }
}

#[test]
fn a_secret_that_is_not_an_active_orchestrators_does_nothing() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let secret = approved_live(home.path());
    let agent = connect_default_agent(home.path(), "Demo");
    let (store, project) = store_of(home.path());
    let server = Running::start(home.path());
    let url = format!("/api/projects/{project}/tasks/1");
    let delete = |value: &str| {
        server.request(
            "DELETE",
            &url,
            None,
            &with_secret(value),
            Some("application/json"),
        )
    };
    // An agent's own secret, an invented one, and none at all.
    for value in [agent.as_str(), "orch_invented", ""] {
        assert_eq!(delete(value).status, 403, "{value}");
    }
    assert_eq!(server.request("DELETE", &url, None, &[], None).status, 403);
    // A secret of another project's connection does not work here.
    let other = store.create_project("Other", Utc::now()).unwrap().id;
    let elsewhere = format!("/api/projects/{other}/tasks/1");
    let reply = server.request("DELETE", &elsewhere, None, &with_secret(&secret), None);
    assert_eq!(reply.status, 403);
    assert!(store.task(&project, 1).is_ok(), "the card is untouched");
    // A revoked connection stops working at once.
    let id = store.orchestrator_connections(&project).unwrap()[0]
        .id
        .clone();
    store
        .revoke_orchestrator(&project, &id, Utc::now())
        .unwrap();
    assert_eq!(delete(&secret).status, 403);
    assert!(store.task(&project, 1).is_ok());
}

#[test]
fn an_approved_chat_acts_through_the_command_and_an_unapproved_one_cannot() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let (store, project) = store_of(home.path());
    let server = Running::start(home.path());
    let go = home.path().join("go");
    let child = spawn_chat(
        home.path(),
        &[
            "orchestrate request --no-wait --json",
            // Not approved yet: nothing happens.
            "orchestrate rm 1 --json",
            "WAIT",
            // Approved: the board applies its own rule, that only an archived card is deleted.
            "orchestrate rm 1 --json",
            "WAIT",
            "orchestrate rm 1 --json",
            "orchestrate rm 1 --json",
        ],
        &go,
    );
    let mut waited = 0;
    while store.approval_requests(&project).unwrap().is_empty() && waited < 200 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        waited += 1;
    }
    std::thread::sleep(std::time::Duration::from_millis(1500));
    assert!(
        store.task(&project, 1).is_ok(),
        "an unapproved chat deletes nothing"
    );
    store
        .approve_orchestrator(
            &project,
            "Q-1",
            ApprovedVia::Local,
            Utc::now(),
            &board_work(&store),
        )
        .unwrap();
    std::fs::write(&go, "").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2500));
    store.archive_task(&project, 1, Utc::now()).unwrap();
    std::fs::write(&go, "").unwrap();
    let results = exits(child);
    assert_eq!(results[0].0, 0, "{}", results[0].1);
    assert_eq!(results[1].0, 1, "{}", results[1].1);
    assert!(results[1].1.contains("not_connected"), "{}", results[1].1);
    assert_eq!(results[2].0, 1, "{}", results[2].1);
    assert!(
        results[2].1.contains("task_not_archived"),
        "{}",
        results[2].1
    );
    assert_eq!(results[3].0, 0, "{}", results[3].1);
    assert!(store.task(&project, 1).is_err());
    assert_eq!(results[4].0, 1, "{}", results[4].1);
    assert!(results[4].1.contains("task_not_found"), "{}", results[4].1);
    server.stop();
    // A chat that was never approved cannot use the command at all.
    let (code, _, err) = run_cli(
        home.path(),
        &["--project", "Demo", "orchestrate", "rm", "1", "--json"],
    );
    assert_eq!(code, 1);
    assert!(
        err.contains("orchestrator_refused")
            || err.contains("not_connected")
            || err.contains("no_session"),
        "{err}"
    );
}
