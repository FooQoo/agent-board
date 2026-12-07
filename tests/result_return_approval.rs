//! `result return` to a protected card: a chat the user opened returns a report to an agent's
//! card in Doing, which it may not write. The command asks the user to approve this one report,
//! and writes it only with that approval. The approval names the card, the words, and the chat;
//! it is refused when denied, withdrawn, expired, or changed, and it grants nothing else. The
//! chat is a stand-in `claude` script run by `sh`, so the real CLI finds it among its ancestors.

mod common;

use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use board_core::business::decisions::record::{ApprovalKind, MessageState, Question};
use board_core::business::store::{ApprovedRequest, ApprovedVia, FileStore};
use board_core::domain::{Actor, ChangeContext, Column, ProjectId};
use serde_json::Value;
use tempfile::tempdir;

use common::{Running, demo_project, run_cli};

/// The stand-in chat: it runs each line of the file it is given as arguments of the real CLI and
/// prints the exit code after each. A line `@wait FILE` waits until FILE exists, so the test can
/// act between two commands of the same chat.
const CHAT: &str = r#"#!/bin/sh
AGBOARD_BIN="$1"
LINES="$2"
while IFS= read -r line; do
  case "$line" in
    @wait\ *)
      f="${line#@wait }"
      i=0
      while [ ! -f "$f" ] && [ $i -lt 600 ]; do sleep 0.05; i=$((i+1)); done
      ;;
    *)
      eval "\"$AGBOARD_BIN\" --project Demo $line" 2>&1
      echo "EXIT:$?"
      ;;
  esac
done < "$LINES"
"#;

/// One met acceptance condition, so a card can go to Doing.
const AC: &str =
    "--desc=---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: true\n---\n";

static COUNTER: AtomicUsize = AtomicUsize::new(0);

const RETURN: &str = "result return 1 --summary 'Fixed the date format' --checked 'Unit tests pass' --link https://github.com/example/app/pull/7 --final";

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
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(&list, text).unwrap();
    let mut command = Command::new("sh");
    command.env_remove("AGBOARD_CONNECTION_SECRET");
    for (key, value) in extra {
        command.env(key, value);
    }
    command
        .arg(&script)
        .arg(env!("CARGO_BIN_EXE_agboard"))
        .arg(&list)
        .env("AGBOARD_AUTOSTART", "0")
        .env("AGBOARD_OPEN_BROWSER", "0")
        .env("AGBOARD_WATCH", "poll")
        .env("AGBOARD_HOME", home)
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .current_dir(home)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Read the chat's output up to the end of its next command: what it printed and its exit code.
fn next(out: &mut impl BufRead) -> (i32, Vec<Value>) {
    let mut events = Vec::new();
    loop {
        let mut line = String::new();
        assert_ne!(out.read_line(&mut line).unwrap(), 0, "the chat ended early");
        let line = line.trim_end();
        if let Some(code) = line.strip_prefix("EXIT:") {
            return (code.parse().unwrap(), events);
        }
        events.push(serde_json::from_str(line).unwrap_or_else(|_| panic!("not JSON: {line}")));
    }
}

/// A chat that runs `lines`, with a reader of its output.
struct Chat {
    child: Child,
    out: BufReader<std::process::ChildStdout>,
}

impl Chat {
    fn start(home: &Path, lines: &[&str]) -> Self {
        Self::start_with(home, lines, &[])
    }

    fn start_with(home: &Path, lines: &[&str], extra: &[(&str, &str)]) -> Self {
        let mut child = spawn_chat(home, lines, extra);
        let out = BufReader::new(child.stdout.take().unwrap());
        Self { child, out }
    }

    fn next(&mut self) -> (i32, Vec<Value>) {
        next(&mut self.out)
    }
}

impl Drop for Chat {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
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

fn approve(home: &Path, id: &str) -> ApprovedRequest {
    let (store, project) = store_of(home);
    store
        .approve_request(
            &project,
            id,
            ApprovedVia::Local,
            chrono::Utc::now(),
            &|_| Ok(false),
        )
        .unwrap()
}

fn deny(home: &Path, id: &str) {
    let (store, project) = store_of(home);
    store
        .deny_orchestrator(&project, id, chrono::Utc::now())
        .unwrap();
}

fn card(home: &Path, id: &str) -> Value {
    let (code, out, err) = run_cli(home, &["--project", "Demo", "show", id, "--json"]);
    assert_eq!(code, 0, "{err}");
    serde_json::from_str::<Value>(&out).unwrap()["task"].clone()
}

fn results(home: &Path, id: &str) -> usize {
    card(home, id)["results"].as_array().unwrap().len()
}

fn go(home: &Path, name: &str) -> String {
    home.join(name).display().to_string()
}

fn release(home: &Path, name: &str) {
    std::fs::write(home.join(name), "").unwrap();
}

/// Card #1 of Demo is an agent's card in Doing, ready for its final result.
fn demo() -> tempfile::TempDir {
    let home = tempdir().unwrap();
    demo_project(home.path());
    home
}

#[test]
fn a_card_the_chat_may_write_takes_the_report_without_asking() {
    let home = demo();
    let (code, _, err) = run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "add",
            "Todo card",
            AC,
            "--assignee",
            "ai",
            "--actor",
            "human",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let mut chat = Chat::start(
        home.path(),
        &["result return 2 --summary 'Fixed it' --json"],
    );
    let (code, events) = chat.next();
    assert_eq!(code, 0, "{events:?}");
    assert_eq!(events[0]["created"], true);
    assert!(events[0].get("approval").is_none());
    assert!(requests(home.path()).is_empty(), "nothing was asked");
}

#[test]
fn a_protected_card_takes_the_one_approved_report_once() {
    let home = demo();
    let before = results(home.path(), "1");
    let wait = format!("@wait {}", go(home.path(), "approved"));
    let ask = format!("{RETURN} --no-wait --json");
    let mut chat = Chat::start(home.path(), &[&ask, &wait, &ask, &ask]);

    // Asked: nothing is written, and the board holds one urgent request for this report.
    let (code, events) = chat.next();
    assert_eq!(code, 0, "{events:?}");
    let asked = &events[0];
    assert_eq!(asked["type"], "approval_requested");
    assert_eq!(asked["id"], "Q-1");
    assert_eq!(asked["taskId"], 1);
    assert_eq!(results(home.path(), "1"), before);
    let question = &requests(home.path())[0];
    let approval = question.approval.as_ref().unwrap();
    assert_eq!(approval.kind, ApprovalKind::ResultReturn);
    assert_eq!(approval.phrase, asked["phrase"].as_str().unwrap());
    let report = approval.report.as_ref().unwrap();
    assert_eq!(
        (report.task_id, report.finish, report.as_final),
        (1, true, true)
    );
    assert!(question.urgent.is_some() && question.tasks.is_empty());
    for words in [
        "#1",
        "Implement sharing",
        "Fixed the date format",
        "Unit tests pass",
        "pull/7",
    ] {
        assert!(question.body.contains(words), "{words}: {}", question.body);
    }

    // Approving opens no connection: it answers the request.
    assert_eq!(
        approve(home.path(), "Q-1"),
        ApprovedRequest::Report { task_id: 1 }
    );
    let (store, project) = store_of(home.path());
    assert!(store.orchestrator_connections(&project).unwrap().is_empty());
    release(home.path(), "approved");

    // The same command now writes the report, as the final result, and the card completes.
    let (code, events) = chat.next();
    assert_eq!(code, 0, "{events:?}");
    let written = &events[0];
    assert_eq!(written["approval"], "Q-1");
    assert_eq!(written["created"], true);
    assert_eq!(written["outcome"], "final");
    assert_eq!(written["done"], true);
    assert_eq!(results(home.path(), "1"), before + 1);

    // A retry returns the same result and asks nothing.
    let (code, events) = chat.next();
    assert_eq!(code, 0, "{events:?}");
    assert_eq!(events[0]["created"], false);
    assert_eq!(events[0]["result"], written["result"]);
    assert_eq!(results(home.path(), "1"), before + 1);
    assert_eq!(requests(home.path()).len(), 1);
}

#[test]
fn the_approval_writes_neither_other_words_nor_another_card() {
    let home = demo();
    // Card #2 is a second protected card.
    let (code, _, err) = run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "add",
            "Second",
            AC,
            "--assignee",
            "ai",
            "--actor",
            "human",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let (store, project) = store_of(home.path());
    store
        .move_work_task_for_user(
            &project,
            2,
            Column::Doing,
            ChangeContext {
                actor: Actor::Human,
                reason: "Start.".into(),
            },
            chrono::Utc::now(),
        )
        .unwrap();
    let wait = format!("@wait {}", go(home.path(), "approved"));
    let ask = "result return 1 --summary 'Fixed it' --no-wait --json";
    let mut chat = Chat::start(
        home.path(),
        &[
            ask,
            &wait,
            "result return 1 --summary 'Fixed it, and more' --no-wait --json",
            "result return 2 --summary 'Fixed it' --no-wait --json",
            "mv 1 done --reason 'Done.' --actor ai --json",
        ],
    );
    let (code, _) = chat.next();
    assert_eq!(code, 0);
    approve(home.path(), "Q-1");
    release(home.path(), "approved");
    let before = (results(home.path(), "1"), results(home.path(), "2"));

    // Other words: a new request, nothing written.
    let (code, events) = chat.next();
    assert_eq!(code, 0, "{events:?}");
    assert_eq!(events[0]["type"], "approval_requested");
    assert_eq!(events[0]["id"], "Q-2");
    // Another card: a new request too, nothing written.
    let (code, events) = chat.next();
    assert_eq!(code, 0, "{events:?}");
    assert_eq!(events[0]["type"], "approval_requested");
    assert_eq!(events[0]["taskId"], 2);
    assert_eq!(
        (results(home.path(), "1"), results(home.path(), "2")),
        before
    );
    // The approval moves no card.
    let (code, _) = chat.next();
    assert_ne!(code, 0);
    assert_eq!(card(home.path(), "1")["taskStatus"], "doing");
    // The report the chat no longer sends was withdrawn when it asked for another one.
    let states: Vec<MessageState> = requests(home.path()).iter().map(Question::state).collect();
    assert_eq!(states[0], MessageState::Closed);
    assert_eq!(states[1], MessageState::Withdrawn);
    assert_eq!(states[2], MessageState::Open);
}

#[test]
fn a_denied_request_writes_nothing_and_the_wait_ends_with_exit_7() {
    let home = demo();
    let _server = Running::start(home.path());
    let line = format!("{RETURN} --timeout 30 --json");
    let mut chat = Chat::start(home.path(), &[&line]);
    let mut first = String::new();
    chat.out.read_line(&mut first).unwrap();
    let asked: Value = serde_json::from_str(first.trim()).unwrap();
    assert_eq!(asked["type"], "approval_requested");
    let before = results(home.path(), "1");
    deny(home.path(), asked["id"].as_str().unwrap());
    let (code, events) = chat.next();
    assert_eq!(code, 7, "{events:?}");
    assert_eq!(events.last().unwrap()["type"], "denied");
    assert_eq!(results(home.path(), "1"), before);
    assert_eq!(card(home.path(), "1")["taskStatus"], "doing");
}

#[test]
fn an_approval_while_waiting_writes_the_report() {
    let home = demo();
    let _server = Running::start(home.path());
    let line = format!("{RETURN} --timeout 30 --json");
    let mut chat = Chat::start(home.path(), &[&line]);
    let mut first = String::new();
    chat.out.read_line(&mut first).unwrap();
    let asked: Value = serde_json::from_str(first.trim()).unwrap();
    approve(home.path(), asked["id"].as_str().unwrap());
    let (code, events) = chat.next();
    assert_eq!(code, 0, "{events:?}");
    let written = events.last().unwrap();
    assert_eq!(written["approval"], asked["id"]);
    assert_eq!(written["outcome"], "final");
}

#[test]
fn a_change_of_the_card_while_waiting_is_judged_again_and_never_widens_the_approval() {
    let home = demo();
    // Asked while a condition is unmet: approved as a report.
    let task = card(home.path(), "1");
    let path = {
        let (code, out, _) = run_cli(home.path(), &["--project", "Demo", "progress", "--json"]);
        assert_eq!(code, 0);
        let table: Value = serde_json::from_str(&out).unwrap();
        table["unassigned"][0]["taskPath"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("done: true", "done: false")).unwrap();
    assert_eq!(task["taskStatus"], "doing");

    let wait = format!("@wait {}", go(home.path(), "approved"));
    let ask = format!("{RETURN} --no-wait --json");
    let mut chat = Chat::start(home.path(), &[&ask, &wait, &ask]);
    let (code, _) = chat.next();
    assert_eq!(code, 0);
    let report = requests(home.path())[0]
        .approval
        .clone()
        .unwrap()
        .report
        .unwrap();
    assert!(!report.as_final);
    approve(home.path(), "Q-1");
    // While the request waited the condition was met: the card is ready now, but the approval
    // was for a report, so it stays a report.
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("done: false", "done: true")).unwrap();
    release(home.path(), "approved");
    let (code, events) = chat.next();
    assert_eq!(code, 0, "{events:?}");
    assert_eq!(events[0]["outcome"], "report");
    assert_eq!(
        events[0]["reportOnly"],
        serde_json::json!(["approved_as_report"])
    );
    assert_eq!(events[0]["done"], false);
}

#[test]
fn a_card_that_became_done_while_waiting_takes_nothing() {
    let home = demo();
    let wait = format!("@wait {}", go(home.path(), "approved"));
    let ask = format!("{RETURN} --no-wait --json");
    let mut chat = Chat::start(home.path(), &[&ask, &wait, &ask]);
    let (code, _) = chat.next();
    assert_eq!(code, 0);
    approve(home.path(), "Q-1");
    let (store, project) = store_of(home.path());
    store
        .move_work_task_for_user(
            &project,
            1,
            Column::Done,
            ChangeContext {
                actor: Actor::Human,
                reason: "Finished by hand.".into(),
            },
            chrono::Utc::now(),
        )
        .unwrap();
    let before = results(home.path(), "1");
    release(home.path(), "approved");
    let (code, events) = chat.next();
    assert_ne!(code, 0, "{events:?}");
    assert_eq!(results(home.path(), "1"), before);
}

#[test]
fn an_approval_from_another_chat_or_after_its_time_is_refused() {
    let home = demo();
    let ask = format!("{RETURN} --no-wait --json");
    let mut first = Chat::start(home.path(), &[&ask]);
    let (code, _) = first.next();
    assert_eq!(code, 0);
    approve(home.path(), "Q-1");
    drop(first);
    // Another chat with the same words finds no approval of its own: it is asked again.
    let mut other = Chat::start(home.path(), &[&ask]);
    let (code, events) = other.next();
    assert_eq!(code, 0, "{events:?}");
    assert_eq!(events[0]["type"], "approval_requested");
    assert_eq!(events[0]["id"], "Q-2");
    assert_eq!(results(home.path(), "1"), 0);
}

#[test]
fn a_session_the_board_started_is_never_asked() {
    let home = demo();
    let ask = format!("{RETURN} --no-wait --json");
    let mut chat = Chat::start_with(
        home.path(),
        &[&ask],
        &[("AGBOARD_CONNECTION_SECRET", "conn_not_this_card")],
    );
    let (code, events) = chat.next();
    assert_eq!(code, 1, "{events:?}");
    assert_eq!(events[0]["error"]["code"], "return_refused");
    assert!(
        events[0]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("board_session"),
        "{events:?}"
    );
    assert!(requests(home.path()).is_empty());
}

#[test]
fn a_command_outside_a_chat_cannot_be_approved() {
    let home = demo();
    let (code, _, err) = run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "result",
            "return",
            "1",
            "--summary",
            "Fixed",
            "--json",
        ],
    );
    assert_eq!(code, 1, "{err}");
    let error: Value = serde_json::from_str(err.trim()).unwrap();
    assert_eq!(error["error"]["code"], "return_refused");
    assert!(err.contains("no_session"), "{err}");
    assert!(requests(home.path()).is_empty());
}
