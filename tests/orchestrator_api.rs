//! The person-only side of orchestrators: approving, denying, listing, and ending them over
//! HTTP, and the sweep that ends the ones whose chat is gone. The chat is a stand-in process
//! running the real command, so the secret is the one the command generated.

mod common;

use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use board_core::business::decisions::record::{Approval, ApprovalKind, MessageState};
use board_core::business::store::{ApprovedVia, FileStore};
use board_core::domain::{Actor, ProjectId};
use board_core::error::CliError;
use board_core::foundation::process::fingerprint_of;
use board_core::system::store::RuntimeStore;
use chrono::{DateTime, Duration, TimeZone, Utc};
use common::{Running, connect_default_agent, demo_project, run_cli, run_cli_with_connection};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const CHAT: &str = "#!/bin/sh\n\"$1\" --project Demo orchestrate request --no-wait --json\nexec </dev/null >/dev/null 2>&1\nwhile :; do sleep 1; done\n";

/// The check of approval that a chat runs no work of the board, read from the store's data area.
fn board_work(
    store: &board_core::business::store::FileStore,
) -> impl Fn(&[(u32, String)]) -> Result<bool, board_core::error::CliError> {
    let shared = store.shared_dir().to_path_buf();
    move |processes| board_core::system::runs::runs_board_work(&shared, processes)
}

fn demo() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    home
}

fn store_of(home: &Path) -> (FileStore, ProjectId) {
    let store = FileStore::open(&home.join("shared"));
    let project = store.project_by_name("Demo").unwrap().id;
    (store, project)
}

/// A chat that stays open until the test ends, as the user's chat does while it is approved: the
/// server's sweep ends an orchestrator whose chat is gone.
struct Chat(std::process::Child);

impl Drop for Chat {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A chat the user opened asks for approval with the real command; returns the question ID and
/// the chat, which stays open while it is held.
fn real_request(home: &Path) -> (String, Chat) {
    let dir = home.join("chat");
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("claude");
    std::fs::write(&script, CHAT).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut child = Command::new("sh")
        .arg(&script)
        .arg(env!("CARGO_BIN_EXE_agboard"))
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
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let event: Value = serde_json::from_str(&line).unwrap_or_else(|_| panic!("{line}"));
    (event["id"].as_str().unwrap().to_string(), Chat(child))
}

fn secret_files(home: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(home.join("orchestrator-secrets"))
        .map(|dir| dir.map(|e| e.unwrap().path()).collect())
        .unwrap_or_default()
}

fn the_secret(home: &Path) -> String {
    let files = secret_files(home);
    assert_eq!(files.len(), 1);
    std::fs::read_to_string(&files[0])
        .unwrap()
        .trim()
        .to_string()
}

/// Ask a question as an AI session: a write that needs a connection.
fn ask_as(home: &Path, secret: Option<&str>) -> i32 {
    let json = common::decision_json("Which plan?");
    let args = [
        "--project",
        "Demo",
        "message",
        "ask",
        "--actor",
        "ai",
        "--task",
        "1",
        "--questions-json",
        &json,
        "--no-wait",
        "--kind",
        "decision",
    ];
    let (code, out, err) = match secret {
        Some(secret) => run_cli_with_connection(home, secret, &args),
        None => run_cli(home, &args),
    };
    // Shown with a failing test, so a refusal that was not expected says why.
    if code != 0 {
        eprintln!("message ask exited {code}: {out}{err}");
    }
    code
}

fn path(project: &ProjectId, tail: &str) -> String {
    format!("/api/projects/{project}/orchestrators{tail}")
}

fn listed(server: &Running, project: &ProjectId) -> Vec<Value> {
    server.get(&path(project, "")).json()["orchestrators"]
        .as_array()
        .unwrap()
        .clone()
}

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 30, 9, 0, 0).unwrap()
}

/// A made-up chat with a process the board cannot find (its fingerprint never matches).
fn made_up(pid: u32, fingerprint: &str, digest_seed: u32) -> Approval {
    Approval {
        kind: ApprovalKind::Orchestrator,
        tool: "claude-code".into(),
        working_folder: "a-folder".into(),
        session_label: format!("claude-code {pid}"),
        session_key: format!("claude-code:{pid}:abcd"),
        process_pid: pid,
        process_fingerprint: fingerprint.into(),
        secret_digest: format!("{digest_seed:064x}"),
        chain: vec![format!("{}:x", pid + 1), fingerprint.into()],
        phrase: "amber-birch-cedar".into(),
        refused: None,
        report: None,
    }
}

#[test]
fn approving_opens_a_connection_the_chat_can_write_with_and_a_repeat_changes_nothing() {
    let home = demo();
    let (id, _chat) = real_request(home.path());
    let secret = the_secret(home.path());
    let (store, project) = store_of(home.path());
    // Before the approval the secret opens nothing.
    assert_ne!(ask_as(home.path(), Some(&secret)), 0);
    assert_ne!(ask_as(home.path(), None), 0);

    let server = Running::start(home.path());
    let url = path(&project, &format!("/requests/{id}/approve"));
    let reply = server.write("POST", &url, None);
    assert_eq!(reply.status, 200, "{}", reply.body);
    let made = reply.json()["orchestrator"].clone();
    assert_eq!(made["tool"], "claude-code");
    assert_eq!(made["approvedVia"], "local");
    assert!(made["approvedAt"].is_string() && made["lastActivityAt"].is_string());
    assert!(!reply.body.contains(&secret) && !reply.body.contains("secretDigest"));

    let question = &store.approval_requests(&project).unwrap()[0];
    assert_eq!(question.state(), MessageState::Closed);
    assert_eq!(
        question.reply.as_ref().unwrap().choice.as_deref(),
        Some("approve")
    );

    // The secret the command generated now writes a card; without it the same write fails.
    assert_eq!(ask_as(home.path(), Some(&secret)), 0);
    assert_ne!(ask_as(home.path(), None), 0);

    let found = listed(&server, &project);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["id"], made["id"]);
    assert!(found[0]["workingFolder"].is_string());
    assert!(found[0]["sessionLabel"].is_string());

    // Approving again is the same answer; it opens no second connection.
    let again = server.write("POST", &url, None);
    assert_eq!(again.status, 200, "{}", again.body);
    assert_eq!(again.json()["orchestrator"]["id"], made["id"]);
    assert_eq!(listed(&server, &project).len(), 1);
    // Denying an approved request is too late.
    let deny = path(&project, &format!("/requests/{id}/deny"));
    let late = server.write("POST", &deny, None);
    assert_eq!(late.status, 409, "{}", late.body);
}

#[test]
fn approving_from_the_phone_entrance_is_recorded_as_the_phone() {
    let home = demo();
    let (id, _chat) = real_request(home.path());
    let (store, project) = store_of(home.path());
    let view = store
        .approve_orchestrator(
            &project,
            &id,
            ApprovedVia::Phone,
            Utc::now(),
            &board_work(&store),
        )
        .unwrap();
    assert_eq!(view.approved_via.as_deref(), Some("phone"));
}

#[test]
fn denying_answers_the_request_and_opens_nothing() {
    let home = demo();
    let (id, _chat) = real_request(home.path());
    let secret = the_secret(home.path());
    let (store, project) = store_of(home.path());
    let server = Running::start(home.path());
    let deny = path(&project, &format!("/requests/{id}/deny"));
    let reply = server.write("POST", &deny, None);
    assert_eq!(reply.status, 200, "{}", reply.body);
    let question = &store.approval_requests(&project).unwrap()[0];
    assert_eq!(question.state(), MessageState::Closed);
    assert_eq!(
        question.reply.as_ref().unwrap().choice.as_deref(),
        Some("deny")
    );
    assert!(listed(&server, &project).is_empty());
    assert_ne!(ask_as(home.path(), Some(&secret)), 0);
    // A denied request cannot be approved afterwards.
    let approve = path(&project, &format!("/requests/{id}/approve"));
    let late = server.write("POST", &approve, None);
    assert_eq!(late.status, 409, "{}", late.body);
    assert!(store.orchestrator_connections(&project).unwrap().is_empty());
}

#[test]
fn an_expired_withdrawn_refused_or_unknown_request_cannot_be_approved() {
    let home = demo();
    let (store, project) = store_of(home.path());
    let approve = |id: &str, at| {
        store.approve_orchestrator(&project, id, ApprovedVia::Local, at, &board_work(&store))
    };
    store
        .file_orchestrator_request(&project, made_up(10, "10:a", 1), t0())
        .unwrap();
    let error = approve("Q-1", t0() + Duration::seconds(600)).unwrap_err();
    assert!(
        matches!(&error, CliError::OrchestratorRefused { reason } if reason == "expired"),
        "{error:?}"
    );

    store
        .file_orchestrator_request(&project, made_up(11, "11:a", 2), t0())
        .unwrap();
    store
        .withdraw_message(&project, "Q-2", Actor::Ai, t0())
        .unwrap();
    let error = approve("Q-2", t0()).unwrap_err();
    assert!(
        matches!(error, CliError::QuestionWithdrawn { .. }),
        "{error:?}"
    );

    let mut refused = made_up(12, "12:a", 3);
    refused.refused = Some("board_session".into());
    store
        .file_orchestrator_request(&project, refused, t0())
        .unwrap();
    let error = approve("Q-3", t0()).unwrap_err();
    assert!(
        matches!(error, CliError::QuestionWithdrawn { .. }),
        "{error:?}"
    );

    let error = approve("Q-99", t0()).unwrap_err();
    assert!(
        matches!(error, CliError::MessageNotFound { .. }),
        "{error:?}"
    );
    assert!(store.orchestrator_connections(&project).unwrap().is_empty());
}

#[test]
fn a_chat_that_became_board_work_after_it_asked_is_refused_at_approval() {
    let home = demo();
    let (store, project) = store_of(home.path());
    store
        .file_orchestrator_request(&project, made_up(20, "20:a", 4), t0())
        .unwrap();
    // A process of its chain is now the process of work the board has not released.
    RuntimeStore::open(&home.path().join("agboard.db")).unwrap();
    let connection = rusqlite::Connection::open(home.path().join("agboard.db")).unwrap();
    connection
        .execute_batch("PRAGMA foreign_keys = OFF")
        .unwrap();
    connection
        .execute(
            "INSERT INTO scheduler_dispatches (attempt_id, work_id, state, pid, process_fingerprint)
             VALUES (1, 1, 'running', 21, '21:x')",
            [],
        )
        .unwrap();
    let error = store
        .approve_orchestrator(
            &project,
            "Q-1",
            ApprovedVia::Local,
            t0(),
            &board_work(&store),
        )
        .unwrap_err();
    assert!(
        matches!(&error, CliError::OrchestratorRefused { reason } if reason == "board_session"),
        "{error:?}"
    );
    assert!(store.orchestrator_connections(&project).unwrap().is_empty());
    assert_eq!(
        store.approval_requests(&project).unwrap()[0].state(),
        MessageState::Open
    );
}

#[test]
fn revoking_kills_the_secret_and_deletes_its_file() {
    let home = demo();
    let (id, _chat) = real_request(home.path());
    let secret = the_secret(home.path());
    let (_store, project) = store_of(home.path());
    let server = Running::start(home.path());
    let approve = path(&project, &format!("/requests/{id}/approve"));
    let made = server.write("POST", &approve, None).json();
    let connection = made["orchestrator"]["id"].as_str().unwrap().to_string();
    assert_eq!(ask_as(home.path(), Some(&secret)), 0);

    let target = path(&project, &format!("/{connection}"));
    let reply = server.write("DELETE", &target, None);
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert!(secret_files(home.path()).is_empty());
    assert_ne!(ask_as(home.path(), Some(&secret)), 0);
    assert!(listed(&server, &project).is_empty());
    let gone = server.write("DELETE", &target, None);
    assert_eq!(gone.status, 404, "{}", gone.body);
}

fn secret_file_of(home: &Path, pid: u32, fingerprint: &str) -> PathBuf {
    let hash: String = Sha256::digest(fingerprint.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let dir = home.join("orchestrator-secrets");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{pid}-{}", &hash[..16]));
    std::fs::write(&file, "orch_x").unwrap();
    file
}

#[test]
fn the_sweep_ends_connections_of_gone_or_idle_chats_and_deletes_their_secrets() {
    let home = demo();
    let (store, project) = store_of(home.path());
    let me = std::process::id();
    let mine = fingerprint_of(me);
    // One chat is gone (its fingerprint matches no process), one is this live process.
    store
        .file_orchestrator_request(&project, made_up(30, "30:gone", 5), t0())
        .unwrap();
    store
        .file_orchestrator_request(&project, made_up(me, &mine, 6), t0())
        .unwrap();
    store
        .approve_orchestrator(
            &project,
            "Q-1",
            ApprovedVia::Local,
            t0(),
            &board_work(&store),
        )
        .unwrap();
    store
        .approve_orchestrator(
            &project,
            "Q-2",
            ApprovedVia::Local,
            t0(),
            &board_work(&store),
        )
        .unwrap();
    let gone_file = secret_file_of(home.path(), 30, "30:gone");
    let live_file = secret_file_of(home.path(), me, &mine);

    let ended = store.sweep_orchestrators(&project, t0()).unwrap();
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert!(!gone_file.exists() && live_file.exists());
    assert_eq!(store.orchestrator_connections(&project).unwrap().len(), 1);

    // The live one stays while it is active and goes after 12 hours without activity.
    let later = t0() + Duration::hours(11);
    assert!(
        store
            .sweep_orchestrators(&project, later)
            .unwrap()
            .is_empty()
    );
    let later = t0() + Duration::hours(13);
    assert_eq!(store.sweep_orchestrators(&project, later).unwrap().len(), 1);
    assert!(!live_file.exists());
    assert!(store.orchestrator_connections(&project).unwrap().is_empty());
}

#[test]
fn an_orchestrator_credential_cannot_use_these_routes_and_no_chat_path_answers() {
    let home = demo();
    let (id, _chat) = real_request(home.path());
    let secret = the_secret(home.path());
    let (store, project) = store_of(home.path());
    let server = Running::start(home.path());
    let approve = path(&project, &format!("/requests/{id}/approve"));
    // The secret in any header, without the page's token, is a forbidden write.
    let headers = vec![
        ("Authorization".to_string(), format!("Bearer {secret}")),
        ("X-Agboard-Connection-Secret".to_string(), secret.clone()),
        (
            "Origin".to_string(),
            format!("http://127.0.0.1:{}", server.port()),
        ),
    ];
    for (method, target) in [
        ("POST", approve.clone()),
        ("POST", path(&project, &format!("/requests/{id}/deny"))),
        ("DELETE", path(&project, "/C-anything")),
    ] {
        let reply = server.request(method, &target, None, &headers, Some("application/json"));
        assert_eq!(reply.status, 403, "{method} {target}: {}", reply.body);
    }
    assert_eq!(
        store.approval_requests(&project).unwrap()[0].state(),
        MessageState::Open
    );

    // The messages route and the command line refuse to answer an approval request.
    let body = json!({"answers": [{"questionId": id, "choiceId": "approve"}]}).to_string();
    let answers = format!("/api/projects/{project}/messages/answers");
    let answered = server.write("POST", &answers, Some(&body));
    assert_eq!(answered.status, 403, "{}", answered.body);
    assert_eq!(answered.code(), "human_only");
    let (code, _, err) = run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "answer",
            &id,
            "--actor",
            "human",
            "--via",
            "chat",
            "--choice",
            "approve",
            "--json",
        ],
    );
    assert_eq!(code, 1);
    assert!(err.contains("human_only"), "{err}");
    assert!(store.orchestrator_connections(&project).unwrap().is_empty());
    // An agent's own connection secret is no credential here either.
    let agent = connect_default_agent(home.path(), "Demo");
    let bearer = vec![("Authorization".to_string(), format!("Bearer {agent}"))];
    let by_agent = server.request("POST", &approve, None, &bearer, None);
    assert_eq!(by_agent.status, 403);
}

#[test]
fn the_screen_lists_only_requests_that_wait_for_a_person() {
    let home = demo();
    let (store, project) = store_of(home.path());
    // A request the board turned away is stored withdrawn and never shown.
    let mut refused = made_up(40, "40:a", 7);
    refused.refused = Some("board_session".into());
    store
        .file_orchestrator_request(&project, refused, Utc::now())
        .unwrap();
    let (id, _chat) = real_request(home.path());
    let server = Running::start(home.path());
    let url = path(&project, "/requests");
    let shown = server.get(&url).json();
    let shown = shown["requests"].as_array().unwrap();
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(shown[0]["id"], id);
    assert!(shown[0]["phrase"].is_string() && shown[0]["workingFolder"].is_string());
    assert!(shown[0]["sessionLabel"].is_string() && shown[0]["expiresAt"].is_string());
    assert!(!shown[0].to_string().contains("ecret"));
    let deny = path(&project, &format!("/requests/{id}/deny"));
    assert_eq!(server.write("POST", &deny, None).status, 200);
    assert!(
        server.get(&url).json()["requests"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_waiting_request_is_an_ordinary_message_with_two_choices_and_no_secret() {
    let home = demo();
    let (store, project) = store_of(home.path());
    // A request the board turned away is stored withdrawn and never listed.
    let mut refused = made_up(50, "50:a", 8);
    refused.refused = Some("board_session".into());
    store
        .file_orchestrator_request(&project, refused, Utc::now())
        .unwrap();
    let (id, _chat) = real_request(home.path());
    // An old request that nobody decided is not listed either.
    let old = store
        .file_orchestrator_request(
            &project,
            made_up(51, "51:a", 9),
            Utc::now() - Duration::hours(1),
        )
        .unwrap();
    let server = Running::start(home.path());
    let base = format!("/api/projects/{project}/messages");
    let listed = server.get(&format!("{base}?status=all")).json();
    let ids: Vec<&str> = listed["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [id.as_str()], "{listed}");
    let message = &listed["messages"][0];
    assert_eq!(message["status"], "open");
    assert!(message["urgent"].is_string());
    assert_eq!(message["choices"][0]["id"], "approve");
    assert_eq!(message["choices"][1]["id"], "deny");
    assert!(message["approval"]["phrase"].is_string());
    assert!(!message.to_string().contains("ecret"));
    assert!(!message.to_string().contains("digest"));
    let detail = server.get(&format!("{base}/{id}")).json();
    assert_eq!(detail["question"]["approval"]["tool"], "claude-code");
    assert!(
        detail["question"]["body"]
            .as_str()
            .unwrap()
            .contains("Code:")
    );
    let gone = server.get(&format!("{base}/{}", old.question.id));
    assert_eq!(gone.status, 404, "{}", gone.body);
    // The generic answer route still refuses, and the person's route decides.
    let answer = json!({"answers": [{"questionId": id, "choiceId": "approve"}]}).to_string();
    let refused = server.write("POST", &format!("{base}/answers"), Some(&answer));
    assert!(refused.body.contains("human_only"), "{}", refused.body);
    let deny = path(&project, &format!("/requests/{id}/deny"));
    assert_eq!(server.write("POST", &deny, None).status, 200);
    let after = server.get(&format!("{base}?status=open")).json();
    assert!(after["messages"].as_array().unwrap().is_empty(), "{after}");
}
