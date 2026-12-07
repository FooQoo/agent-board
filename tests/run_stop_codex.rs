//! A person stops the run of a card whose session is a live Codex app-server: the running turn
//! is interrupted with `turn/interrupt`, the input is closed so the app-server leaves, the card
//! goes to Paused with one history entry, and a later note resumes the saved thread. The
//! provider is a stand-in `codex` script on `PATH`. Each test runs in its own process, so the
//! `PATH` change is private.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState};
use chrono::Utc;
use common::{Running, multipart};
use serde_json::Value;

/// A tiny `codex app-server`: the first turn never ends by itself; `turn/interrupt` answers `{}`
/// and ends it; the process exits when stdin closes.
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
        i=0
        while [ ! -f "$OUT/go" ] && [ $i -lt 200 ]; do sleep 0.1; i=$((i+1)); done
      fi;;
    *'"method":"turn/interrupt"'*)
      echo "{{\"id\":$id,\"result\":{{}}}}"
      echo "{{\"method\":\"turn/completed\",\"params\":{{\"threadId\":\"thr-1\",\"turn\":{{\"id\":\"turn-3\",\"status\":\"interrupted\"}}}}}}";;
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

fn human(reason: &str) -> ChangeContext {
    ChangeContext {
        actor: Actor::Human,
        reason: reason.into(),
    }
}

impl Board {
    fn start() -> Board {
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
                Some("codex"),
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
        format!("/api/projects/{}/tasks/{}/{tail}", self.project, self.card)
    }

    fn post(&self, tail: &str) -> (u16, Value) {
        let reply = self.server.write("POST", &self.url(tail), Some("{}"));
        (
            reply.status,
            serde_json::from_str(&reply.body).unwrap_or(Value::Null),
        )
    }

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn rpc(&self, n: u32) -> Vec<Value> {
        std::fs::read_to_string(self.out.join(format!("rpc-{n}.log")))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = std::fs::write(self.out.join("go"), "");
        let _ = &self.home;
    }
}

#[test]
fn stopping_a_live_codex_run_interrupts_the_turn_and_a_note_resumes_the_thread() {
    let board = Board::start();
    assert_eq!(board.post("run").0, 202);
    board.wait_for("the first turn", |b| b.out.join("started-1").exists());
    board.wait_for("the thread id to be saved", |b| {
        let reply = b.server.get(&b.url("run"));
        serde_json::from_str::<Value>(&reply.body).unwrap()["session"]["nativeId"] == "thr-1"
    });
    board
        .store
        .set_agent_status(
            &board.project,
            board.card,
            RunState::Running,
            human("start"),
            Utc::now(),
        )
        .unwrap();

    let (status, body) = board.post("run/stop");
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["stopped"], true);
    assert_eq!(body["run"]["state"], "ended", "{body}");
    assert_eq!(body["run"]["stopped"], true);
    assert_eq!(body["task"]["agentStatus"], "paused");
    let methods: Vec<String> = board
        .rpc(1)
        .iter()
        .map(|l| l["method"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(methods.last().map(String::as_str), Some("turn/interrupt"));
    // No retry follows the stop.
    std::thread::sleep(Duration::from_millis(2500));
    assert!(!board.out.join("started-2").exists());

    let reply = board.server.write_multipart(
        "POST",
        &format!("/api/projects/{}/messages/requests", board.project),
        multipart(
            "b0und",
            &[
                ("text", "Continue."),
                ("targetTaskId", &board.card.to_string()),
            ],
            &[],
        ),
        "b0und",
    );
    assert_eq!(reply.status, 201, "{}", reply.body);
    board.wait_for("the resumed turn", |b| b.out.join("started-2").exists());
    let rpc = board.rpc(2);
    assert_eq!(rpc[2]["method"], "thread/resume");
    assert_eq!(rpc[2]["params"]["threadId"], "thr-1");
}
