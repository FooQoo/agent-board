//! A note for a card whose run is a live Codex session is steered into its running turn through
//! `codex app-server` (`way=live`), the session ends cleanly once its turn is over, and a later
//! note resumes the saved thread. The provider is a stand-in `codex` script on `PATH` that
//! speaks just enough of the JSON-RPC protocol. Each test runs in its own process, so the
//! `PATH` change is private.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use chrono::Utc;
use common::{Running, multipart};
use serde_json::Value;

/// The stand-in provider: a tiny `codex app-server`. It records every request line, answers
/// the handshake and the turn requests with canned replies, ends the turn when it is steered
/// (or when a turn is started a second time), and exits when stdin closes.
fn write_fake_codex(bin: &Path, out: &Path) {
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
n=$(ls "$OUT" | grep -c '^rpc-')
n=$((n+1))
printf '%s\n' "$@" > "$OUT/args-$n.txt"
while IFS= read -r line; do
  printf '%s\n' "$line" >> "$OUT/rpc-$n.log"
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*) echo "{{\"id\":$id,\"result\":{{}}}}";;
    *'"method":"thread/start"'*|*'"method":"thread/resume"'*)
      echo "{{\"id\":$id,\"result\":{{\"thread\":{{\"id\":\"thr-1\"}}}}}}";;
    *'"method":"turn/start"'*)
      echo "{{\"id\":$id,\"result\":{{\"turn\":{{\"id\":\"turn-$id\"}}}}}}"
      echo "{{\"method\":\"turn/started\",\"params\":{{\"threadId\":\"thr-1\",\"turn\":{{\"id\":\"turn-$id\"}}}}}}"
      touch "$OUT/started-$n"
      if [ "$n" = 2 ]; then
        echo "{{\"method\":\"turn/completed\",\"params\":{{\"threadId\":\"thr-1\",\"turn\":{{\"id\":\"turn-$id\"}}}}}}"
      fi;;
    *'"method":"turn/steer"'*)
      echo "{{\"id\":$id,\"result\":{{\"turnId\":\"turn-3\"}}}}"
      echo "{{\"method\":\"turn/completed\",\"params\":{{\"threadId\":\"thr-1\",\"turn\":{{\"id\":\"turn-3\"}}}}}}";;
  esac
done
touch "$OUT/closed-$n"
"#,
        out = out.display(),
    );
    let path = bin.join("codex");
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
    fn start(with_tool: bool) -> Board {
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let workspace = home.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        store
            .bind_folder(&project, &std::fs::canonicalize(&workspace).unwrap())
            .unwrap();
        let tool = with_tool.then_some("codex");
        let agent = store
            .register_agent(
                &project,
                "Coder",
                board_core::business::store::AgentRoles::NONE,
                tool,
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
            .move_work_task_for_user(
                &project,
                card,
                Column::Doing,
                ChangeContext {
                    actor: Actor::Human,
                    reason: String::new(),
                },
                Utc::now(),
            )
            .unwrap();
        let out = home.path().join("out");
        let bin = home.path().join("bin");
        std::fs::create_dir(&out).unwrap();
        std::fs::create_dir(&bin).unwrap();
        write_fake_codex(&bin, &out);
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
        self.server
            .write(
                "POST",
                &self.url(&format!("tasks/{}/run", self.card)),
                Some("{}"),
            )
            .status
    }

    fn send(&self, text: &str) -> (u16, Value) {
        let reply = self.server.write_multipart(
            "POST",
            &self.url("messages/requests"),
            multipart(
                "b0und",
                &[("text", text), ("targetTaskId", &self.card.to_string())],
                &[],
            ),
            "b0und",
        );
        let body = serde_json::from_str(&reply.body).unwrap_or(Value::Null);
        (reply.status, body)
    }

    fn run_state(&self) -> Value {
        let reply = self
            .server
            .get(&self.url(&format!("tasks/{}/run", self.card)));
        serde_json::from_str(&reply.body).unwrap()
    }

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The request lines the n-th start received, parsed.
    fn rpc(&self, n: u32) -> Vec<Value> {
        self.read(&format!("rpc-{n}.log"))
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.out.join(name)).unwrap_or_default()
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = std::fs::write(self.out.join("go"), "");
        let _ = &self.home;
        let _ = &self.store;
    }
}

fn methods(lines: &[Value]) -> Vec<String> {
    lines
        .iter()
        .map(|l| l["method"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_note_for_a_running_codex_card_steers_its_turn_and_the_session_ends_when_idle() {
    let board = Board::start(true);
    assert_eq!(board.run_now(), 202);
    board.wait_for("the first turn to start", |b| {
        b.out.join("started-1").exists()
    });
    // The child is the app-server, and the task text goes in as the first turn.
    // Subagents are off for an ordinary card, under both names the feature has.
    assert_eq!(
        board.read("args-1.txt"),
        "-c\nsandbox_workspace_write.network_access=true\n-c\nfeatures.multi_agent=false\n-c\nfeatures.multi_agent_v2=false\napp-server\n--listen\nstdio://\n"
    );
    let rpc = board.rpc(1);
    assert_eq!(
        methods(&rpc),
        ["initialize", "initialized", "thread/start", "turn/start"]
    );
    assert_eq!(rpc[2]["params"]["sandbox"], "workspace-write");
    // What the sandbox would not allow comes to the board's permission table.
    assert_eq!(rpc[2]["params"]["approvalPolicy"], "on-request");
    assert!(
        rpc[3]["params"]["input"][0]["text"]
            .as_str()
            .unwrap()
            .contains("do it")
    );
    // The session id is the thread id, which the next start resumes.
    board.wait_for("the thread id to be saved", |b| {
        b.run_state()["session"]["nativeId"] == "thr-1"
    });

    let (status, body) = board.send("Use the new API.");
    assert_eq!(status, 201, "{body}");
    assert!(body["liveWorkId"].as_i64().is_some(), "{body}");
    assert_eq!(body["request"]["delivery"]["way"], "live");
    let rpc = board.rpc(1);
    let steer = rpc.last().unwrap();
    assert_eq!(steer["method"], "turn/steer");
    assert_eq!(steer["params"]["threadId"], "thr-1");
    assert!(
        steer["params"]["expectedTurnId"]
            .as_str()
            .is_some_and(|id| id.starts_with("turn-")),
        "{steer}"
    );
    assert!(
        steer["params"]["input"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Use the new API.")
    );

    // The turn ended and nothing more was sent: stdin closes, the app-server exits cleanly, and
    // the run counts as done.
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    assert_eq!(board.run_state()["exitCode"], 0);
    // The note shows in the run log, once, as one typed into the live session.
    let log = board.url(&format!("tasks/{}/run/log", board.card));
    let notes = board.server.logged_notes(&log);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0]["text"], "Use the new API.");
    assert_eq!(notes[0]["noteWay"], "live");

    // After the end a note resumes the saved thread through the app-server again.
    let (status, body) = board.send("After the end.");
    assert_eq!(status, 201, "{body}");
    assert!(body["resumedWorkId"].as_i64().is_some(), "{body}");
    assert_eq!(body["request"]["delivery"]["way"], "resume");
    board.wait_for("the resumed turn to start", |b| {
        b.out.join("started-2").exists()
    });
    let rpc = board.rpc(2);
    assert_eq!(
        methods(&rpc),
        ["initialize", "initialized", "thread/resume", "turn/start"]
    );
    assert_eq!(rpc[2]["params"]["threadId"], "thr-1");
    assert!(
        rpc[3]["params"]["input"][0]["text"]
            .as_str()
            .unwrap()
            .contains("After the end.")
    );
    // The note that resumed the session shows in the log too, at the end of the run before.
    let notes = board.server.logged_notes(&log);
    let texts: Vec<&str> = notes.iter().filter_map(|n| n["text"].as_str()).collect();
    assert_eq!(texts, ["Use the new API.", "After the end."], "{notes:?}");
    assert_eq!(notes[1]["noteWay"], "resume");
    assert!(notes[1]["noteId"].as_str().is_some(), "{notes:?}");
}
