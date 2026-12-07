//! Run now on a card that ran before resumes the card's saved provider session, and a session
//! that cannot be resumed is replaced by a new one, with the reason in the card's history. The
//! provider is a stand-in `claude` script on `PATH` that records its arguments. Each test runs
//! in its own process, so the `PATH` change is private.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use chrono::Utc;
use common::Running;
use serde_json::Value;

/// The stand-in provider. The n-th start records its arguments as `args-<n>.txt` and its first
/// message as `stdin-<n>.txt`. A new session reports the id `session-<n>`; a resumed one
/// reports the id it resumes, unless `broken` exists, when it fails without reporting any.
fn write_fake_claude(bin: &Path, out: &Path) {
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
n=$(ls "$OUT" | grep -c '^args-')
n=$((n+1))
printf '%s\n' "$@" > "$OUT/args-$n.txt"
IFS= read -r first
printf '%s' "$first" > "$OUT/stdin-$n.txt"
id="session-$n"
while [ $# -gt 0 ]; do
  case "$1" in
    --resume) id="$2"; resumed=1 ;;
    --session-id) id="$2" ;;
  esac
  shift
done
if [ -n "$resumed" ] && [ -f "$OUT/broken" ]; then
  echo "No conversation found with session ID: $id" >&2
  exit 1
fi
echo '{{"type":"system","subtype":"init","session_id":"'"$id"'"}}'
echo '{{"type":"result","subtype":"success","session_id":"'"$id"'","result":"ok","permission_denials":[]}}'
cat > /dev/null
"#,
        out = out.display(),
    );
    let path = bin.join("claude");
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Board {
    _home: tempfile::TempDir,
    out: PathBuf,
    server: Running,
    project: ProjectId,
    card: i64,
    store: FileStore,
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
                Some("claude-code"),
                Utc::now(),
            )
            .unwrap();
        let card = store
            .create_task(
                &project,
                NewTask {
                    title: "Work".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It is done.\n    done: false\n---\ndo it".into(),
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
            _home: home,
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

    fn started(&self, n: u32) -> bool {
        self.out.join(format!("stdin-{n}.txt")).exists()
    }

    /// Run now, and wait until the n-th start of the provider has ended.
    fn run_and_end(&self, n: u32) {
        assert_eq!(self.run_now(), 202);
        self.wait_for(&format!("start {n}"), |b| b.started(n));
        self.wait_for(&format!("start {n} to end"), |b| {
            b.run_state()["state"] == "ended"
        });
    }

    fn stdin(&self, n: u32) -> String {
        std::fs::read_to_string(self.out.join(format!("stdin-{n}.txt"))).unwrap_or_default()
    }

    /// The session the n-th start resumed, or `None` for a new session.
    fn resumed(&self, n: u32) -> Option<String> {
        let args = std::fs::read_to_string(self.out.join(format!("args-{n}.txt"))).unwrap();
        let lines: Vec<&str> = args.lines().collect();
        let at = lines.iter().position(|l| *l == "--resume")?;
        Some(lines[at + 1].to_owned())
    }

    /// The session the n-th start opened, which our own agent chose with `--session-id`.
    fn opened(&self, n: u32) -> String {
        let args = std::fs::read_to_string(self.out.join(format!("args-{n}.txt"))).unwrap();
        let lines: Vec<&str> = args.lines().collect();
        let at = lines
            .iter()
            .position(|l| *l == "--session-id")
            .expect("--session-id");
        lines[at + 1].to_owned()
    }

    fn history(&self) -> Vec<String> {
        let task = self.store.task(&self.project, self.card).unwrap();
        task.history.into_iter().map(|h| h.reason).collect()
    }
}

#[test]
fn run_now_resumes_the_saved_session_and_asks_to_continue_with_the_card_now() {
    let board = Board::start();
    board.run_and_end(1);
    assert_eq!(board.resumed(1), None, "the first run opens a new session");
    assert!(
        !board.stdin(1).contains("Continue the work"),
        "{}",
        board.stdin(1)
    );

    // A person edits the card between the runs; the resumed session gets the new text.
    board
        .store
        .edit_task(
            &board.project,
            board.card,
            None,
            Some(
                "---\nacceptance:\n  - id: AC-1\n    text: It is done.\n    done: false\n---\ndo it, then test it",
            ),
            Utc::now(),
        )
        .unwrap();
    board.run_and_end(2);
    assert_eq!(board.resumed(2), Some(board.opened(1)));
    let first = board.stdin(2);
    assert!(first.contains("Continue the work of board task"), "{first}");
    assert!(first.contains("acceptance conditions"), "{first}");
    assert!(first.contains("do it, then test it"), "{first}");
    assert!(
        !board.history().iter().any(|h| h.contains("new session")),
        "a resume needs no explanation: {:?}",
        board.history()
    );
}

#[test]
fn a_session_that_cannot_be_resumed_is_replaced_and_the_history_says_why() {
    let board = Board::start();
    board.run_and_end(1);

    // The saved session is gone on the provider's side: the resume fails without an id, and
    // the scheduler's retry of the same run opens a new session instead of failing again.
    std::fs::write(board.out.join("broken"), "").unwrap();
    assert_eq!(board.run_now(), 202);
    board.wait_for("the failed resume", |b| b.started(2));
    assert_eq!(board.resumed(2), Some(board.opened(1)));
    board.wait_for("the retry", |b| b.started(3));
    assert_eq!(board.resumed(3), None, "the retry starts a new session");
    // The new session starts with what the earlier runs did, since it cannot continue them.
    let retry = board.stdin(3);
    assert!(retry.contains("## What the earlier runs did"), "{retry}");
    board.wait_for("the retry to end", |b| b.run_state()["state"] == "ended");
    assert!(
        board
            .history()
            .iter()
            .any(|h| h.contains("could not be resumed")),
        "{:?}",
        board.history()
    );

    // The new session is the one saved now, so the next run resumes it.
    std::fs::remove_file(board.out.join("broken")).unwrap();
    board.run_and_end(4);
    assert_eq!(board.resumed(4), Some(board.opened(3)));
}
