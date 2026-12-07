//! A person stops the run of a card: the child is interrupted and, when it stays, killed with
//! its group; the card goes to Paused with one history entry; and the session stays saved, so
//! Run now or a note resumes it. The provider is a
//! stand-in `claude` script on `PATH`. Each test runs in its own process, so the `PATH` change
//! is private.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState};
use chrono::Utc;
use common::{Running, multipart};
use serde_json::Value;

/// The stand-in provider. The first start reads its instruction, prints the init event of a
/// session, and then either reads stdin until it closes (`graceful`) or ignores stdin and
/// interrupt signals (`stubborn`). Later starts record their arguments and wait for `go`.
fn write_fake_claude(bin: &Path, out: &Path, stubborn: bool) {
    let first_run = if stubborn {
        r#"trap '' INT
touch "$OUT/started"
while :; do sleep 1; done"#
    } else {
        r#"touch "$OUT/started"
while IFS= read -r line; do printf '%s\n' "$line" >> "$OUT/more.log"; done
touch "$OUT/closed""#
    };
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
n=$(ls "$OUT" | grep -c '^args-')
n=$((n+1))
printf '%s\n' "$@" > "$OUT/args-$n.txt"
IFS= read -r first
printf '%s' "$first" > "$OUT/stdin-$n.txt"
sid=x
prev=
for a in "$@"; do
  case "$prev" in --session-id|--resume) sid="$a" ;; esac
  prev="$a"
done
echo '{{"type":"system","subtype":"init","session_id":"'"$sid"'"}}'
if [ "$n" = 1 ]; then
{first_run}
else
  touch "$OUT/started-$n"
  i=0
  while [ ! -f "$OUT/go" ] && [ $i -lt 200 ]; do sleep 0.1; i=$((i+1)); done
echo '{{"type":"result","subtype":"success","session_id":"'"$sid"'","result":"ok","permission_denials":[]}}'
cat > /dev/null
fi
"#,
        out = out.display(),
    );
    let path = bin.join("claude");
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Board {
    home: tempfile::TempDir,
    out: PathBuf,
    server: Running,
    project: ProjectId,
    card: i64,
    store: FileStore,
}

impl Board {
    fn start(stubborn: bool) -> Board {
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let workspace = home.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        store
            .bind_folder(&project, &std::fs::canonicalize(&workspace).unwrap())
            .unwrap();
        let agent = store
            .register_agent(
                &project,
                "Coder",
                board_core::business::store::AgentRoles::NONE,
                Some("claude-code"),
                Utc::now(),
            )
            .unwrap();
        let card = store
            .create_task(
                &project,
                NewTask {
                    title: "Work".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\ndo it".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                Utc::now(),
            )
            .unwrap()
            .id;
        store
            .assign_task_agent(
                &project,
                card,
                Some(&agent.id),
                &board_core::system::runs::state::overlay_tasks,
                Utc::now(),
            )
            .unwrap();
        store
            .move_work_task_for_user(&project, card, Column::Doing, human(""), Utc::now())
            .unwrap();
        let out = home.path().join("out");
        let bin = home.path().join("bin");
        std::fs::create_dir(&out).unwrap();
        std::fs::create_dir(&bin).unwrap();
        write_fake_claude(&bin, &out, stubborn);
        let path = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        unsafe { std::env::set_var("PATH", path) };
        // Our own agent is the board's binary started again.
        unsafe { std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard")) };
        let server = Running::start(home.path());
        Board {
            home,
            out,
            server,
            project,
            card,
            store,
        }
    }

    fn url(&self, tail: &str) -> String {
        format!("/api/projects/{}/{tail}", self.project)
    }

    fn run_now(&self) -> u16 {
        self.post_card("run").0
    }

    fn stop(&self) -> (u16, Value) {
        self.post_card("run/stop")
    }

    fn post_card(&self, tail: &str) -> (u16, Value) {
        let reply = self.server.write(
            "POST",
            &self.url(&format!("tasks/{}/{tail}", self.card)),
            Some("{}"),
        );
        (
            reply.status,
            serde_json::from_str(&reply.body).unwrap_or(Value::Null),
        )
    }

    fn send(&self, fields: &[(&str, &str)]) -> (u16, Value) {
        let card = self.card.to_string();
        let mut all = vec![("targetTaskId", card.as_str())];
        all.extend_from_slice(fields);
        let reply = self.server.write_multipart(
            "POST",
            &self.url("messages/requests"),
            multipart("b0und", &all, &[]),
            "b0und",
        );
        (
            reply.status,
            serde_json::from_str(&reply.body).unwrap_or(Value::Null),
        )
    }

    fn run_state(&self) -> Value {
        let reply = self
            .server
            .get(&self.url(&format!("tasks/{}/run", self.card)));
        serde_json::from_str(&reply.body).unwrap()
    }

    /// The agent reports the card running, as the session does when it starts working.
    fn set_running(&self) {
        self.store
            .set_agent_status(
                &self.project,
                self.card,
                RunState::Running,
                human("start"),
                Utc::now(),
            )
            .unwrap();
    }

    fn agent_status(&self) -> RunState {
        self.store
            .task(&self.project, self.card)
            .unwrap()
            .agent_status
    }

    /// The text of every file of the card that holds its history.
    fn task_files(&self) -> String {
        fn walk(dir: &Path, out: &mut String) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.file_name().is_some_and(|n| n == "TASK.md") {
                    out.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
                }
            }
        }
        let mut text = String::new();
        walk(&self.home.path().join("shared"), &mut text);
        text
    }

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn start_running_card(&self) {
        assert_eq!(self.run_now(), 202);
        self.wait_for("the session to start", |b| b.out.join("started").exists());
        self.set_running();
        assert_eq!(self.run_state()["state"], "running");
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = std::fs::write(self.out.join("go"), "");
    }
}

fn human(reason: &str) -> ChangeContext {
    ChangeContext {
        actor: Actor::Human,
        reason: reason.into(),
    }
}

#[test]
fn stopping_a_run_interrupts_it_pauses_the_card_once_and_run_now_resumes_it() {
    let board = Board::start(false);
    board.start_running_card();
    let before = board.task_files().matches("reason:").count();

    let (status, body) = board.stop();
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["stopped"], true);
    assert_eq!(body["run"]["state"], "ended", "{body}");
    assert_eq!(body["run"]["stopped"], true);
    assert_eq!(body["task"]["agentStatus"], "paused");
    assert_eq!(board.agent_status(), RunState::Paused);

    // The session was interrupted and its input closed; our own agent ended the child.
    let more = std::fs::read_to_string(board.out.join("more.log")).unwrap_or_default();
    let line: Value = serde_json::from_str(more.lines().next().expect("an interrupt")).unwrap();
    assert_eq!(line["type"], "control_request");
    assert_eq!(line["request"]["subtype"], "interrupt");

    // Exactly one history entry, and the run's own end added none.
    let files = board.task_files();
    assert_eq!(
        files.matches("A person stopped the run.").count(),
        1,
        "{files}"
    );
    assert_eq!(files.matches("reason:").count(), before + 1, "{files}");
    assert!(!files.contains("The board's session ended"), "{files}");

    // The run is final: it is not retried.
    std::thread::sleep(Duration::from_millis(2500));
    assert!(!board.out.join("args-2.txt").exists());
    assert_eq!(board.run_state()["state"], "ended");

    // Run now resumes the saved session from where it stopped, without a note.
    assert_eq!(board.run_now(), 202);
    board.wait_for("the resumed start", |b| b.out.join("stdin-2.txt").exists());
    let first = std::fs::read_to_string(board.out.join("stdin-2.txt")).unwrap_or_default();
    assert!(first.contains("Continue the work of board task"), "{first}");
    let args = std::fs::read_to_string(board.out.join("args-2.txt")).unwrap();
    let lines: Vec<&str> = args.lines().collect();
    let at = lines
        .iter()
        .position(|l| *l == "--resume")
        .expect("--resume");
    // The session the first run opened, which our own agent chose with `--session-id`.
    let first_args = std::fs::read_to_string(board.out.join("args-1.txt")).unwrap();
    let first_lines: Vec<&str> = first_args.lines().collect();
    let opened = first_lines
        .iter()
        .position(|l| *l == "--session-id")
        .expect("--session-id");
    assert_eq!(lines[at + 1], first_lines[opened + 1]);
    board.wait_for("the resumed run", |b| b.run_state()["state"] == "running");
    assert_eq!(board.run_state()["stopped"], false);
}

#[test]
fn a_child_that_ignores_the_interrupt_is_killed_after_the_grace() {
    let board = Board::start(true);
    board.start_running_card();
    let started = Instant::now();
    let (status, body) = board.stop();
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["stopped"], true);
    assert_eq!(body["run"]["state"], "ended", "{body}");
    assert_eq!(body["run"]["stopped"], true);
    // When the board closes its input, our own agent closes the CLI's input, asks its process
    // group to stop, and kills what is left after a few seconds.
    assert!(
        started.elapsed() < Duration::from_secs(30),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(board.agent_status(), RunState::Paused);
    assert_eq!(
        board
            .task_files()
            .matches("A person stopped the run.")
            .count(),
        1
    );
    // The session id is still saved: a note resumes it.
    let (status, body) = board.send(&[("text", "Continue.")]);
    assert_eq!(status, 201, "{body}");
    assert!(body["resumedWorkId"].as_i64().is_some(), "{body}");
}

#[test]
fn stopping_a_card_with_no_active_run_changes_nothing() {
    let board = Board::start(false);
    let before = board.task_files();
    let (status, body) = board.stop();
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["stopped"], false);
    assert_eq!(body["run"]["state"], "none");
    assert_eq!(board.task_files(), before);
}

#[test]
fn only_the_board_page_can_stop_a_run() {
    let board = Board::start(false);
    board.start_running_card();
    let path = board.url(&format!("tasks/{}/run/stop", board.card));
    // No page token: an agent or a connected session is refused before anything is read.
    let refused = board
        .server
        .request("POST", &path, Some("{}"), &[], Some("application/json"));
    assert_eq!(refused.status, 403, "{}", refused.body);
    assert_eq!(board.run_state()["state"], "running");
    assert_eq!(board.agent_status(), RunState::Running);
}

#[test]
fn the_request_route_stops_the_run_and_keeps_the_note_for_the_resume() {
    let board = Board::start(false);
    board.start_running_card();
    let (status, body) = board.send(&[("text", "Hold on, use the other API."), ("stop", "true")]);
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["stopped"], true);
    assert_eq!(body["run"]["state"], "ended", "{body}");
    assert_eq!(body["task"]["agentStatus"], "paused");
    // The note is kept, and not delivered by this request.
    assert_eq!(body["request"]["delivery"]["state"], "pending", "{body}");
    assert!(body.get("resumedWorkId").is_none(), "{body}");
    std::thread::sleep(Duration::from_millis(2500));
    assert!(!board.out.join("args-2.txt").exists());

    // The next note resumes the session with both.
    let (status, body) = board.send(&[("text", "And add a test.")]);
    assert_eq!(status, 201, "{body}");
    assert!(body["resumedWorkId"].as_i64().is_some(), "{body}");
    board.wait_for("the resumed start", |b| b.out.join("stdin-2.txt").exists());
    let first = std::fs::read_to_string(board.out.join("stdin-2.txt")).unwrap();
    assert!(first.contains("use the other API"), "{first}");
    assert!(first.contains("add a test"), "{first}");
}

#[test]
fn a_stop_without_text_stores_no_note_and_a_stop_needs_a_card() {
    let board = Board::start(false);
    board.start_running_card();
    let (status, body) = board.send(&[("stop", "true")]);
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["stopped"], true);
    assert!(body.get("request").is_none(), "{body}");
    let reply = board.server.write_multipart(
        "POST",
        &board.url("messages/requests"),
        multipart("b0und", &[("text", "x"), ("stop", "true")], &[]),
        "b0und",
    );
    assert_eq!(reply.status, 422, "{}", reply.body);
}
