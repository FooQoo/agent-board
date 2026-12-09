//! `agboard orchestrate`: a chat the user opened by hand asks to be an orchestrator. The chat is
//! a stand-in `claude` script run by `sh`, so the real CLI finds it among its ancestors; no
//! environment variable names it. The secret stays in a private file, the board holds only its
//! digest, and only a board-written urgent question reaches the user.

mod common;

use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use board_core::business::decisions::record::{MessageState, Question};
use board_core::business::store::FileStore;
use board_core::domain::ProjectId;
use board_core::foundation::process::fingerprint_of;
use board_core::system::store::RuntimeStore;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tempfile::tempdir;

use common::{Running, connect_default_agent, demo_project, run_cli};

/// The stand-in chat: it waits for `$GO` when there is one, then runs each line of the file
/// it is given as arguments of the real CLI and prints the exit code after each.
const CHAT: &str = r#"#!/bin/sh
AGBOARD_BIN="$1"
LINES="$2"
if [ -n "$GO" ]; then
  i=0
  while [ ! -f "$GO" ] && [ $i -lt 400 ]; do sleep 0.05; i=$((i+1)); done
fi
while IFS= read -r line; do
  eval "\"$AGBOARD_BIN\" $line" 2>&1
  echo "EXIT:$?"
done < "$LINES"
"#;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn spawn_chat(home: &Path, lines: &[&str], extra: &[(&str, &str)]) -> Child {
    let dir = home.join("chat");
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("claude");
    std::fs::write(&script, CHAT).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let list = dir.join(format!(
        "lines-{}.txt",
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let text: String = lines
        .iter()
        .map(|line| format!("--project Demo {line}\n"))
        .collect();
    std::fs::write(&list, text).unwrap();
    let mut command = Command::new("sh");
    command
        .arg(&script)
        .arg(env!("CARGO_BIN_EXE_agboard"))
        .arg(&list)
        .env("AGBOARD_AUTOSTART", "0")
        .env("AGBOARD_OPEN_BROWSER", "0")
        .env("AGBOARD_WATCH", "poll")
        .env("AGBOARD_HOME", home)
        .env_remove("AGBOARD_CONNECTION_SECRET")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .current_dir(home)
        .stdin(Stdio::null())
        .stdout(Stdio::piped());
    for (key, value) in extra {
        command.env(key, value);
    }
    command.spawn().unwrap()
}

/// What each command of a finished chat printed, with its exit code.
fn finish(child: Child) -> Vec<(i32, String)> {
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

fn chat(home: &Path, lines: &[&str]) -> Vec<(i32, String)> {
    finish(spawn_chat(home, lines, &[]))
}

fn first_json(text: &str) -> Value {
    serde_json::from_str(text.lines().next().unwrap_or_default())
        .unwrap_or_else(|_| panic!("not JSON: {text}"))
}

fn store_of(home: &Path) -> (FileStore, ProjectId) {
    let store = FileStore::open(&home.join("shared"));
    let project = store.project_by_name("Demo").unwrap().id;
    (store, project)
}

fn requests(home: &Path) -> Vec<Question> {
    let (store, project) = store_of(home);
    store.approval_requests(&project).unwrap()
}

fn demo() -> tempfile::TempDir {
    let home = tempdir().unwrap();
    demo_project(home.path());
    home
}

fn qa_text(home: &Path, id: &str) -> String {
    let (_, project) = store_of(home);
    let path = home
        .join("shared")
        .join("projects")
        .join(project.as_str())
        .join("qa")
        .join(id)
        .join("QA.md");
    task_record::read_to_string(path).unwrap()
}

#[test]
fn a_request_is_an_urgent_board_written_question_and_the_secret_stays_in_a_private_file() {
    let home = demo();
    let results = chat(
        home.path(),
        &[
            "orchestrate request --no-wait --json",
            "orchestrate status --json",
        ],
    );
    let (code, out) = &results[0];
    assert_eq!(*code, 0, "{out}");
    let event = first_json(out);
    assert_eq!(event["type"], "requested");
    assert_eq!(event["id"], "Q-1");
    assert_eq!(event["resumed"], false);
    let phrase = event["phrase"].as_str().unwrap().to_string();

    let asked = requests(home.path());
    assert_eq!(asked.len(), 1);
    let question = &asked[0];
    assert_eq!(question.state(), MessageState::Open);
    assert!(
        question.urgent.is_some(),
        "stored urgent, so sleep mode never holds it"
    );
    assert!(question.tasks.is_empty() && question.held_at.is_none());
    let ids: Vec<&str> = question.choices.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["approve", "deny"]);
    let approval = question.approval.as_ref().unwrap();
    assert_eq!(approval.tool, "claude-code");
    assert_eq!(approval.phrase, phrase);
    assert!(approval.refused.is_none());
    assert!(question.body.contains(&phrase));
    assert_eq!(
        Path::new(&approval.working_folder).canonicalize().unwrap(),
        home.path().canonicalize().unwrap()
    );
    assert!(
        !approval.chain.is_empty() && approval.chain.last() == Some(&approval.process_fingerprint)
    );

    // The secret is a private file named after the chat's process; the board holds its digest.
    let secrets: Vec<PathBuf> = std::fs::read_dir(home.path().join("orchestrator-secrets"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(secrets.len(), 1);
    assert!(
        secrets[0]
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with(&format!("{}-", approval.process_pid))
    );
    assert_eq!(
        secrets[0].metadata().unwrap().permissions().mode() & 0o777,
        0o600
    );
    let secret = std::fs::read_to_string(&secrets[0]).unwrap();
    let digest: String = Sha256::digest(secret.trim().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(approval.secret_digest, digest);
    let stored = qa_text(home.path(), "Q-1");
    assert!(stored.contains(&digest) && !stored.contains(secret.trim()));
    assert!(!qa_text(home.path(), "Q-1").contains("AGBOARD_CONNECTION_SECRET"));

    // Status finds the same chat and its request.
    let (code, out) = &results[1];
    assert_eq!(*code, 0, "{out}");
    let status: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(status["request"]["id"], "Q-1");
    assert_eq!(status["request"]["state"], "open");
    assert_eq!(status["session"]["tool"], "claude-code");
    assert!(status["connection"].is_null());
}

#[test]
fn a_repeat_from_the_same_chat_returns_the_same_request_and_end_withdraws_it() {
    let home = demo();
    let results = chat(
        home.path(),
        &[
            "orchestrate request --no-wait --json",
            "orchestrate request --no-wait --json",
            "orchestrate end --json",
            "orchestrate request --no-wait --json",
        ],
    );
    let first = first_json(&results[0].1);
    let again = first_json(&results[1].1);
    assert_eq!(
        (first["id"].as_str(), again["id"].as_str()),
        (Some("Q-1"), Some("Q-1"))
    );
    assert_eq!(again["resumed"], true);
    assert_eq!(first["phrase"], again["phrase"]);
    let ended: Value = serde_json::from_str(results[2].1.trim()).unwrap();
    assert_eq!(ended["withdrawn"], "Q-1");
    // After the end the chat asks anew, with a new secret and a new number.
    assert_eq!(first_json(&results[3].1)["id"], "Q-2");
    let asked = requests(home.path());
    assert_eq!(asked[0].state(), MessageState::Withdrawn);
    assert_eq!(asked[1].state(), MessageState::Open);
    assert_ne!(
        asked[0].approval.as_ref().unwrap().secret_digest,
        asked[1].approval.as_ref().unwrap().secret_digest
    );
}

#[test]
fn a_project_holds_three_open_requests() {
    let home = demo();
    for _ in 0..3 {
        let results = chat(home.path(), &["orchestrate request --no-wait --json"]);
        assert_eq!(results[0].0, 0, "{}", results[0].1);
    }
    let results = chat(home.path(), &["orchestrate request --no-wait --json"]);
    assert_eq!(results[0].0, 1);
    let error: Value = serde_json::from_str(results[0].1.trim()).unwrap();
    assert_eq!(error["error"]["code"], "orchestrator_refused");
    assert!(
        error["error"]["message"]
            .as_str()
            .unwrap()
            .contains("too_many_requests")
    );
    assert_eq!(requests(home.path()).len(), 3);
}

#[test]
fn a_session_the_board_started_is_refused_and_nothing_is_stored() {
    let home = demo();
    let secret = connect_default_agent(home.path(), "Demo");
    let child = spawn_chat(
        home.path(),
        &["orchestrate request --no-wait --json"],
        &[("AGBOARD_CONNECTION_SECRET", secret.as_str())],
    );
    let results = finish(child);
    assert_eq!(results[0].0, 1, "{}", results[0].1);
    let error: Value = serde_json::from_str(results[0].1.trim()).unwrap();
    assert_eq!(error["error"]["code"], "orchestrator_refused");
    assert!(
        error["error"]["message"]
            .as_str()
            .unwrap()
            .contains("board_session")
    );
    // Nothing is stored, so a refusal repeated any number of times grows nothing.
    assert!(requests(home.path()).is_empty());
    // Nothing is open for the user, and no secret was kept.
    let open = common::json_ok(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "ls",
            "--status",
            "open",
            "--json",
        ],
    );
    assert!(!open.to_string().contains("Q-1"), "{open}");
    assert!(!home.path().join("orchestrator-secrets").exists());
    // The next real request still gets the first number.
    let results = chat(home.path(), &["orchestrate request --no-wait --json"]);
    assert_eq!(first_json(&results[0].1)["id"], "Q-1");
}

#[test]
fn a_connection_secret_in_the_environment_refuses_whatever_it_is() {
    // Check A does not verify the secret: invalid, revoked, or foreign, it refuses all the same.
    let home = demo();
    for value in ["runtime_not_a_real_secret", " x "] {
        let child = spawn_chat(
            home.path(),
            &["orchestrate request --no-wait --json"],
            &[("AGBOARD_CONNECTION_SECRET", value)],
        );
        let results = finish(child);
        assert_eq!(results[0].0, 1, "{value}: {}", results[0].1);
        assert!(results[0].1.contains("board_session"), "{}", results[0].1);
    }
    assert!(requests(home.path()).is_empty());
    assert!(!home.path().join("orchestrator-secrets").exists());
}

/// Add work the board has not released, run by `pid` with `fingerprint`.
fn record_dispatch(home: &Path, pid: u32, fingerprint: &str, state: &str) {
    RuntimeStore::open(&home.join("agboard.db")).unwrap();
    let connection = rusqlite::Connection::open(home.join("agboard.db")).unwrap();
    connection
        .execute_batch("PRAGMA foreign_keys = OFF")
        .unwrap();
    connection
        .execute(
            "INSERT INTO scheduler_dispatches (attempt_id, work_id, state, pid, process_fingerprint)
             VALUES (1, 1, ?1, ?2, ?3)",
            rusqlite::params![state, pid, fingerprint],
        )
        .unwrap();
}

#[test]
fn a_chat_that_is_the_process_of_board_work_is_refused() {
    let home = demo();
    let go = home.path().join("go");
    let child = spawn_chat(
        home.path(),
        &["orchestrate request --no-wait --json"],
        &[("GO", go.to_str().unwrap())],
    );
    // The stand-in chat is the process the board recorded for its work.
    record_dispatch(
        home.path(),
        child.id(),
        &fingerprint_of(child.id()),
        "running",
    );
    std::fs::write(&go, "").unwrap();
    let results = finish(child);
    assert_eq!(results[0].0, 1, "{}", results[0].1);
    assert!(results[0].1.contains("board_session"), "{}", results[0].1);
    assert!(requests(home.path()).is_empty());
    assert!(!home.path().join("orchestrator-secrets").exists());
}

#[test]
fn any_ancestor_of_board_work_refuses_not_only_the_chat() {
    let home = demo();
    let go = home.path().join("go");
    let child = spawn_chat(
        home.path(),
        &["orchestrate request --no-wait --json"],
        &[("GO", go.to_str().unwrap())],
    );
    // The chat's parent (this test) is the process the board recorded.
    let me = std::process::id();
    record_dispatch(home.path(), me, &fingerprint_of(me), "running");
    std::fs::write(&go, "").unwrap();
    let results = finish(child);
    assert_eq!(results[0].0, 1, "{}", results[0].1);
    assert!(results[0].1.contains("board_session"), "{}", results[0].1);
    assert!(requests(home.path()).is_empty());
}

#[test]
fn work_recorded_with_an_unknown_fingerprint_matches_its_live_process_by_id() {
    let home = demo();
    let go = home.path().join("go");
    let child = spawn_chat(
        home.path(),
        &["orchestrate request --no-wait --json"],
        &[("GO", go.to_str().unwrap())],
    );
    record_dispatch(
        home.path(),
        child.id(),
        &format!("{}:unknown", child.id()),
        "running",
    );
    std::fs::write(&go, "").unwrap();
    let results = finish(child);
    assert_eq!(results[0].0, 1, "{}", results[0].1);
    assert!(results[0].1.contains("board_session"), "{}", results[0].1);
}

#[test]
fn work_that_is_released_or_of_another_process_does_not_refuse_a_chat() {
    for (state, same_fingerprint) in [("released", true), ("running", false)] {
        let home = demo();
        let go = home.path().join("go");
        let child = spawn_chat(
            home.path(),
            &["orchestrate request --no-wait --json"],
            &[("GO", go.to_str().unwrap())],
        );
        let fingerprint = if same_fingerprint {
            fingerprint_of(child.id())
        } else {
            format!("{}:another start", child.id())
        };
        record_dispatch(home.path(), child.id(), &fingerprint, state);
        std::fs::write(&go, "").unwrap();
        let results = finish(child);
        assert_eq!(results[0].0, 0, "{state}: {}", results[0].1);
    }
}

#[test]
fn nobody_can_answer_an_approval_request_from_the_command_line() {
    let home = demo();
    chat(home.path(), &["orchestrate request --no-wait --json"]);
    let _server = common::Running::start(home.path());
    let (code, _, err) = run_cli(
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
            "approve",
            "--json",
        ],
    );
    assert_eq!(code, 1);
    let error: Value = serde_json::from_str(err.trim()).unwrap();
    assert_eq!(error["error"]["code"], "human_only");
    assert_eq!(requests(home.path())[0].state(), MessageState::Open);
    // A request cannot be tied to a task either.
    let (code, _, err) = run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "link",
            "1",
            "Q-1",
            "--actor",
            "ai",
            "--json",
        ],
    );
    assert_ne!(code, 0, "{err}");
    assert_eq!(requests(home.path())[0].state(), MessageState::Open);
}

/// Spawn a chat that waits, and answer its request by writing the reply into the file, as the
/// approval API of the board will.
fn waiting_chat(home: &Path, reply: &str) -> (i32, Vec<Value>) {
    let _server = Running::start(home);
    let mut child = spawn_chat(home, &["orchestrate request --timeout 30 --json"], &[]);
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    out.read_line(&mut line).unwrap();
    assert_eq!(first_json(&line)["type"], "requested", "{line}");
    let path = home
        .join("shared")
        .join("projects")
        .join(store_of(home).1.as_str())
        .join("qa/Q-1/QA.md");
    let text = task_record::read_to_string(&path).unwrap();
    let answered = text.replace(
        "reply: null",
        &format!("reply:\n  choice: {reply}\n  via: ui\n  at: 2026-11-30T09:01:00Z"),
    );
    assert_ne!(text, answered);
    // Replace the file in one step, as the board does: the waiting chat must never read it
    // half written.
    let staged = path.with_extension("md.tmp");
    std::fs::write(&staged, answered).unwrap();
    std::fs::rename(&staged, &path).unwrap();
    let mut rest = String::new();
    std::io::Read::read_to_string(&mut out, &mut rest).unwrap();
    child.wait().unwrap();
    let mut events = Vec::new();
    let mut code = -1;
    for line in rest.lines() {
        match line.strip_prefix("EXIT:") {
            Some(found) => code = found.parse().unwrap(),
            None => events.push(first_json(line)),
        }
    }
    (code, events)
}

#[test]
fn the_wait_ends_with_the_answer_of_the_user() {
    let home = demo();
    let (code, events) = waiting_chat(home.path(), "approve");
    assert_eq!(code, 0, "{events:?}");
    assert_eq!(events.last().unwrap()["type"], "approved");

    let home = demo();
    let (code, events) = waiting_chat(home.path(), "deny");
    assert_eq!(code, 7, "{events:?}");
    assert_eq!(events.last().unwrap()["type"], "denied");
}

#[test]
fn a_wait_that_runs_out_of_time_leaves_the_request_open() {
    let home = demo();
    let _server = Running::start(home.path());
    let results = chat(home.path(), &["orchestrate request --timeout 1 --json"]);
    let (code, out) = &results[0];
    assert_eq!(*code, 5, "{out}");
    assert_eq!(
        out.lines().last().map(first_json).unwrap()["type"],
        "timeout"
    );
    assert_eq!(requests(home.path())[0].state(), MessageState::Open);
}

#[path = "support/task_record.rs"]
mod task_record;
