//! History entries written by an orchestrator carry `by: orchestrator`; every other entry reads
//! and writes as before.

mod common;

use board_core::business::decisions::record::{Approval, ApprovalKind};
use board_core::business::store::history::{ParseMode, compose_task, parse_task};
use board_core::business::store::{ApprovedVia, FileStore};
use board_core::domain::ProjectId;
use board_core::foundation::process::fingerprint_of;
use chrono::Utc;
use common::{Running, demo_project, run_cli_with_connection};
use sha2::{Digest, Sha256};

/// The check of approval that a chat runs no work of the board, read from the store's data area.
fn board_work(
    store: &board_core::business::store::FileStore,
) -> impl Fn(&[(u32, String)]) -> Result<bool, board_core::error::CliError> {
    let shared = store.shared_dir().to_path_buf();
    move |processes| board_core::system::runs::runs_board_work(&shared, processes)
}

fn store_of(home: &std::path::Path) -> (FileStore, ProjectId) {
    let store = FileStore::open(&home.join("shared"));
    let project = store.project_by_name("Demo").unwrap().id;
    (store, project)
}

/// An orchestrator whose chat is this test process (so the sweep leaves it); returns its secret.
fn approved_live(home: &std::path::Path) -> String {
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

fn last_by(store: &FileStore, project: &ProjectId) -> Option<String> {
    store
        .task(project, 1)
        .unwrap()
        .history
        .last()
        .unwrap()
        .by
        .clone()
}

#[test]
fn a_write_over_http_is_marked_only_when_an_orchestrator_made_it() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let secret = approved_live(home.path());
    let (store, project) = store_of(home.path());
    let server = Running::start(home.path());
    let url = format!("/api/projects/{project}/tasks/1/move");
    let body = r#"{"taskStatus":"todo"}"#;

    let by_orchestrator = vec![("X-Agboard-Orchestrator".to_string(), secret)];
    let reply = server.request(
        "POST",
        &url,
        Some(body),
        &by_orchestrator,
        Some("application/json"),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(last_by(&store, &project).as_deref(), Some("orchestrator"));
    // The detail the screen reads carries the mark, so the history row can show it.
    let detail = server
        .get(&format!("/api/projects/{project}/tasks/1/detail"))
        .body;
    assert!(detail.contains(r#""by":"orchestrator""#), "{detail}");

    // A person's move back, with the page's token, carries none.
    let back = server.write("POST", &url, Some(r#"{"taskStatus":"doing"}"#));
    assert_eq!(back.status, 200, "{}", back.body);
    assert_eq!(last_by(&store, &project), None);
    let detail = server
        .get(&format!("/api/projects/{project}/tasks/1/detail"))
        .body;
    let items: Vec<serde_json::Value> = detail
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|event| event["type"] == "history-item")
        .collect();
    assert!(items.last().unwrap().get("by").is_none());
    assert!(items.iter().any(|e| e["by"] == "orchestrator"));
}

#[test]
fn a_write_by_the_command_with_an_orchestrators_secret_is_marked() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let secret = approved_live(home.path());
    let (store, project) = store_of(home.path());
    let question = common::decision_json("Which plan?");
    let (code, _, err) = run_cli_with_connection(
        home.path(),
        &secret,
        &[
            "--project",
            "Demo",
            "message",
            "ask",
            "--actor",
            "ai",
            "--task",
            "1",
            "--questions-json",
            &question,
            "--no-wait",
            "--kind",
            "decision",
        ],
    );
    assert_eq!(code, 0, "{err}");
    assert_eq!(last_by(&store, &project).as_deref(), Some("orchestrator"));
}

#[test]
fn entries_without_a_mark_read_and_write_as_before() {
    let text = "---\nhistory:\n- at: 2026-10-14T00:00:00Z\n  reason: Created.\n- at: 2026-10-15T00:00:00Z\n  reason: Asked.\n  by: orchestrator\n---\n\nBody\n";
    let parsed = parse_task(text, ParseMode::Stored);
    assert!(parsed.defects().is_empty(), "{:?}", parsed.defects());
    assert_eq!(parsed.history[0].by, None);
    assert_eq!(parsed.history[1].by.as_deref(), Some("orchestrator"));
    let written = compose_task(text, &parsed.body, None, &parsed.history).unwrap();
    // The entry that had no mark gets none; the marked one keeps its own.
    assert_eq!(written.matches("by:").count(), 1);
    // Only `orchestrator` is a valid mark.
    let bad = text.replace("by: orchestrator", "by: robot");
    assert!(!parse_task(&bad, ParseMode::Stored).defects().is_empty());
}
