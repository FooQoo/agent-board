//! A note for a card whose run is a live Claude Code session is typed into that session's stdin
//! (`way=live`), and the session ends cleanly once its turn is over. The provider is a stand-in
//! `claude` script on `PATH`. Each test runs in its own process, so the `PATH` change is private.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use chrono::Utc;
use common::{Running, multipart};
use serde_json::Value;

/// The stand-in provider: it reads the first message from stdin, prints the init event of a
/// session, waits for a second message, ends the turn with a result, and then waits until its
/// stdin closes.
fn write_fake_claude(bin: &Path, out: &Path) {
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
printf '%s\n' "$@" > "$OUT/args.txt"
IFS= read -r first
printf '%s' "$first" > "$OUT/stdin-1.txt"
echo '{{"type":"system","subtype":"init","session_id":"stand-in-session"}}'
touch "$OUT/started"
IFS= read -r second
printf '%s' "$second" > "$OUT/stdin-2.txt"
echo '{{"type":"result","subtype":"success","session_id":"stand-in-session","result":"ok","permission_denials":[]}}'
cat > /dev/null
touch "$OUT/closed"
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
    fn start(with_tool: bool) -> Board {
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let workspace = home.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        store
            .bind_folder(&project, &std::fs::canonicalize(&workspace).unwrap())
            .unwrap();
        let tool = with_tool.then_some("claude-code");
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
        write_fake_claude(&bin, &out);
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

#[test]
fn a_note_for_a_running_card_is_typed_into_its_live_session_and_the_session_ends_when_idle() {
    let board = Board::start(true);
    assert_eq!(board.run_now(), 202);
    board.wait_for("the session to start", |b| b.out.join("started").exists());

    // The child reads further messages on stdin; its first instruction is not an argument.
    let args = board.read("args.txt");
    let lines: Vec<&str> = args.lines().collect();
    let at = lines
        .iter()
        .position(|l| *l == "--input-format")
        .expect("--input-format");
    assert_eq!(lines[at + 1], "stream-json");
    assert!(!args.contains("do it"), "the task text is on stdin: {args}");
    let first: Value = serde_json::from_str(&board.read("stdin-1.txt")).unwrap();
    assert_eq!(first["type"], "user");
    assert!(
        first["message"]["content"]
            .as_str()
            .unwrap()
            .contains("do it")
    );

    let (status, body) = board.send("Use the new API.");
    assert_eq!(status, 201, "{body}");
    assert!(body["liveWorkId"].as_i64().is_some(), "{body}");
    assert_eq!(body["request"]["delivery"]["state"], "delivered");
    assert_eq!(body["request"]["delivery"]["way"], "live");

    board.wait_for("the note to reach the session", |b| {
        b.out.join("stdin-2.txt").exists()
    });
    let second: Value = serde_json::from_str(&board.read("stdin-2.txt")).unwrap();
    assert_eq!(second["type"], "user");
    assert!(
        second["message"]["content"]
            .as_str()
            .unwrap()
            .contains("Use the new API.")
    );

    // The turn ended and nothing more was sent: the board closes the input, our own agent
    // ends the session, and the run ends cleanly.
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    assert_eq!(board.run_state()["exitCode"], 0);

    // The delivered note is in the run log exactly once, however often the log is read.
    for _ in 0..2 {
        let log = board
            .server
            .get(&board.url(&format!("tasks/{}/run/log", board.card)));
        assert_eq!(log.status, 200);
        let notes: Vec<&str> = log
            .body
            .lines()
            .filter(|line| line.starts_with("data:") && line.contains("\"user_note\""))
            .collect();
        assert_eq!(notes.len(), 1, "{}", log.body);
        assert!(notes[0].contains("Use the new API."), "{}", notes[0]);
        // The event names the note, and the id is the one the card's note list shows.
        let list = board
            .server
            .get(&board.url(&format!("tasks/{}/notes", board.card)));
        assert_eq!(list.status, 200, "{}", list.body);
        let list: Value = serde_json::from_str(&list.body).unwrap();
        let id = list
            .as_array()
            .or_else(|| list["notes"].as_array())
            .and_then(|all| all.first())
            .and_then(|note| note["id"].as_str())
            .unwrap_or_else(|| panic!("a note id in {list}"));
        assert!(
            notes[0].contains(&format!("\"noteId\":\"{id}\"")),
            "{}",
            notes[0]
        );
    }

    // Once the run is over nothing is live, so a note waits (the card resumes its session).
    let (status, body) = board.send("After the end.");
    assert_eq!(status, 201, "{body}");
    assert!(body.get("liveWorkId").is_none(), "{body}");
}
