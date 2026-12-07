//! A card whose agent changes provider between runs starts a new session in the same worktree,
//! and that session's first message carries what the earlier run did: its conversation, the
//! worktree's branch, commits, and changes, and the card's recent history. The providers are
//! stand-in `codex` and `claude` scripts on `PATH`. Each test runs in its own process, so the
//! `PATH` change is private.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use board_core::business::store::{AgentRoles, FileStore};
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use chrono::Utc;
use common::Running;
use serde_json::Value;

/// A tiny `codex app-server`: it answers the handshake, and its one turn says something, runs a
/// command, commits a file in the folder it runs in, and completes.
fn write_fake_codex(bin: &Path, out: &Path) {
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
pwd > "$OUT/codex-cwd.txt"
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*) echo "{{\"id\":$id,\"result\":{{}}}}";;
    *'"method":"thread/start"'*|*'"method":"thread/resume"'*)
      echo "{{\"id\":$id,\"result\":{{\"thread\":{{\"id\":\"thr-1\"}}}}}}";;
    *'"method":"turn/start"'*)
      echo "work from codex" > codex-work.txt
      git add codex-work.txt >/dev/null 2>&1
      git commit -q -m "Add the codex work" >/dev/null 2>&1
      echo "{{\"id\":$id,\"result\":{{\"turn\":{{\"id\":\"turn-1\"}}}}}}"
      echo "{{\"method\":\"turn/started\",\"params\":{{\"threadId\":\"thr-1\",\"turn\":{{\"id\":\"turn-1\"}}}}}}"
      echo '{{"method":"item/completed","params":{{"threadId":"thr-1","item":{{"type":"agentMessage","id":"i1","text":"I added codex-work.txt; the tests are next."}}}}}}'
      echo '{{"method":"item/completed","params":{{"threadId":"thr-1","item":{{"type":"commandExecution","id":"i2","command":"git commit -m codex-step","aggregatedOutput":"token ghp_abcdefghijklmnopqrstuvwxyz0123","exitCode":0,"status":"completed"}}}}}}'
      echo "{{\"method\":\"turn/completed\",\"params\":{{\"threadId\":\"thr-1\",\"turn\":{{\"id\":\"turn-1\"}}}}}}";;
  esac
done
"#,
        out = out.display(),
    );
    install(bin, "codex", &script);
}

/// A stand-in `claude` that records its first message and reports a session.
fn write_fake_claude(bin: &Path, out: &Path) {
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
IFS= read -r first
printf '%s' "$first" > "$OUT/claude-stdin.txt"
echo '{{"type":"system","subtype":"init","session_id":"claude-session"}}'
echo '{{"type":"result","subtype":"success","session_id":"claude-session","result":"ok","permission_denials":[]}}'
cat > /dev/null
"#,
        out = out.display(),
    );
    install(bin, "claude", &script);
}

fn install(bin: &Path, name: &str, script: &str) {
    let path = bin.join(name);
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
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
    fn start(is_git: bool) -> Board {
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let repo = home.path().join("repo");
        std::fs::create_dir(&repo).unwrap();
        std::fs::write(repo.join("README.md"), "hello\n").unwrap();
        if is_git {
            git(&repo, &["init", "-q", "-b", "main"]);
            git(&repo, &["config", "user.name", "Test"]);
            git(&repo, &["config", "user.email", "test@example.com"]);
            git(&repo, &["add", "."]);
            git(&repo, &["commit", "-q", "-m", "first"]);
        }
        store
            .bind_folder(&project, &std::fs::canonicalize(&repo).unwrap())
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
        let out = home.path().join("out");
        let bin = home.path().join("bin");
        std::fs::create_dir(&out).unwrap();
        std::fs::create_dir(&bin).unwrap();
        write_fake_codex(&bin, &out);
        write_fake_claude(&bin, &out);
        let path = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        unsafe { std::env::set_var("PATH", path) };
        // Our own agent is the board's binary started again.
        unsafe { std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard")) };
        let board = Board {
            server: Running::start(home.path()),
            home,
            out,
            project,
            card,
            store,
        };
        board.assign("Codex coder", "codex");
        board
            .store
            .move_work_task_for_user(
                &board.project,
                card,
                Column::Doing,
                ChangeContext {
                    actor: Actor::Human,
                    reason: String::new(),
                },
                Utc::now(),
            )
            .unwrap();
        board
    }

    fn assign(&self, name: &str, tool: &str) {
        let agent = self
            .store
            .register_agent(
                &self.project,
                name,
                AgentRoles::NONE,
                Some(tool),
                Utc::now(),
            )
            .unwrap();
        self.store
            .assign_task_agent(
                &self.project,
                self.card,
                Some(&agent.id),
                &board_core::system::runs::state::overlay_tasks,
                Utc::now(),
            )
            .unwrap();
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

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.out.join(name)).unwrap_or_default()
    }

    /// The first message the stand-in Claude Code was given, as text.
    fn claude_brief(&self) -> String {
        let line = self.read("claude-stdin.txt");
        let value: Value = serde_json::from_str(&line).unwrap_or(Value::String(line.clone()));
        let mut text = String::new();
        collect_text(&value, &mut text);
        text
    }

    fn history(&self) -> Vec<String> {
        self.store
            .task(&self.project, self.card)
            .unwrap()
            .history
            .into_iter()
            .map(|h| h.reason)
            .collect()
    }
}

/// Every string inside a JSON value, joined.
fn collect_text(value: &Value, out: &mut String) {
    match value {
        Value::String(s) => {
            out.push_str(s);
            out.push('\n');
        }
        Value::Array(items) => items.iter().for_each(|v| collect_text(v, out)),
        Value::Object(map) => map.values().for_each(|v| collect_text(v, out)),
        _ => {}
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = &self.home;
    }
}

#[test]
fn a_new_provider_starts_a_new_session_in_the_same_worktree_with_the_earlier_work() {
    let board = Board::start(true);
    assert_eq!(board.run_now(), 202);
    board.wait_for("the codex run to end", |b| {
        b.run_state()["state"] == "ended"
    });
    let worktree = PathBuf::from(board.read("codex-cwd.txt").trim());
    assert!(
        git(&worktree, &["log", "--format=%s"]).contains("Add the codex work"),
        "the codex run committed in its worktree"
    );

    board.assign("Claude coder", "claude-code");
    assert_eq!(board.run_now(), 202);
    board.wait_for("the claude run to start", |b| {
        !b.read("claude-stdin.txt").is_empty()
    });
    board.wait_for("the claude run to end", |b| {
        b.run_state()["state"] == "ended"
    });

    let brief = board.claude_brief();
    // A new session: the full brief, not the continue message of a resumed one.
    assert!(brief.contains("# Work"), "{brief}");
    assert!(
        !brief.contains("Continue the work of board task"),
        "{brief}"
    );
    assert!(brief.contains("## What the earlier runs did"), "{brief}");
    // The earlier conversation, provider-neutral.
    assert!(brief.contains("Run 1 (codex)"), "{brief}");
    assert!(
        brief.contains("Agent: I added codex-work.txt; the tests are next."),
        "{brief}"
    );
    assert!(brief.contains("Result: token <REDACTED>"), "{brief}");
    // A secret in a tool result is hidden.
    assert!(
        !brief.contains("ghp_abcdefghijklmnopqrstuvwxyz0123"),
        "{brief}"
    );
    // The worktree: its branch, the commit, and the changed file.
    let branch = git(&worktree, &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert!(
        brief.contains(&format!("Branch: `{}`", branch.trim())),
        "{brief}"
    );
    assert!(brief.contains("Add the codex work"), "{brief}");
    assert!(brief.contains("codex-work.txt"), "{brief}");
    // The card's recent history.
    assert!(brief.contains("### Recent card history"), "{brief}");

    // The Claude run worked in the same worktree as the codex run.
    assert!(worktree.join("codex-work.txt").exists());
    let history = board.history();
    assert!(
        history
            .iter()
            .any(|h| h.contains("belongs to codex") && h.contains("same worktree")),
        "{history:?}"
    );
}

#[test]
fn without_an_earlier_log_the_new_session_starts_from_the_card() {
    // A folder that is no git repository and a run whose log is gone: the run still starts.
    let board = Board::start(false);
    assert_eq!(board.run_now(), 202);
    board.wait_for("the codex run to end", |b| {
        b.run_state()["state"] == "ended"
    });
    let logs = board.home.path().join("agboard-logs");
    assert!(logs.exists(), "the codex run wrote its log");
    std::fs::remove_dir_all(&logs).unwrap();

    board.assign("Claude coder", "claude-code");
    assert_eq!(board.run_now(), 202);
    board.wait_for("the claude run to start", |b| {
        !b.read("claude-stdin.txt").is_empty()
    });
    let brief = board.claude_brief();
    assert!(brief.contains("# Work"), "{brief}");
    assert!(brief.contains("do it"), "{brief}");
    assert!(!brief.contains("### The earlier conversation"), "{brief}");
    assert!(!brief.contains("### The worktree"), "{brief}");
}
