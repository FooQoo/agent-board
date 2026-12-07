//! Resuming a stopped run with a chosen agent. The same agent resumes the saved session; another
//! agent starts a new session in the same worktree with the earlier work in its first message.
//! An agent that cannot run cards is refused with the reason. The agents are stand-in `claude`
//! scripts on `PATH`; each test runs in its own process, so the `PATH` change is private.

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

/// A stand-in `claude`: it records its first message in a numbered file and reports a session.
fn claude_script(out: &Path) -> String {
    format!(
        r#"#!/bin/sh
OUT="{out}"
n=$(ls "$OUT"/claude-stdin-*.txt 2>/dev/null | wc -l | tr -d ' ')
IFS= read -r first
printf '%s' "$first" > "$OUT/claude-stdin-$n.txt"
echo '{{"type":"system","subtype":"init","session_id":"claude-session"}}'
echo '{{"type":"result","subtype":"success","session_id":"claude-session","result":"ok","permission_denials":[]}}'
cat > /dev/null
"#,
        out = out.display(),
    )
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}");
}

struct Board {
    _home: tempfile::TempDir,
    out: PathBuf,
    server: Running,
    project: ProjectId,
    card: i64,
    store: FileStore,
    first: String,
    second: String,
}

impl Board {
    fn start() -> Board {
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let repo = home.path().join("repo");
        std::fs::create_dir(&repo).unwrap();
        std::fs::write(repo.join("README.md"), "hello\n").unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["config", "user.name", "Test"]);
        git(&repo, &["config", "user.email", "test@example.com"]);
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "first"]);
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
        let path = bin.join("claude");
        std::fs::write(&path, claude_script(&out)).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let search = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        unsafe { std::env::set_var("PATH", search) };
        // Our own agent is the binary started again.
        unsafe { std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard")) };
        let register = |name: &str| {
            store
                .register_agent(
                    &project,
                    name,
                    AgentRoles::BOTH,
                    Some("claude-code"),
                    Utc::now(),
                )
                .unwrap()
                .id
        };
        let (first, second) = (register("First"), register("Second"));
        store
            .assign_task_agent(
                &project,
                card,
                Some(&first),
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
        Board {
            server: Running::start(home.path()),
            _home: home,
            out,
            project,
            card,
            store,
            first,
            second,
        }
    }

    fn url(&self) -> String {
        format!("/api/projects/{}/tasks/{}/run", self.project, self.card)
    }

    /// Starts the card's run, with the agent a person chose when there is one.
    fn run(&self, agent: Option<&str>) -> (u16, Value) {
        let body = match agent {
            Some(id) => serde_json::json!({ "agentId": id }).to_string(),
            None => "{}".to_owned(),
        };
        let reply = self.server.write("POST", &self.url(), Some(&body));
        let value = serde_json::from_str(&reply.body).unwrap_or(Value::Null);
        (reply.status, value)
    }

    fn state(&self) -> Value {
        serde_json::from_str(&self.server.get(&self.url()).body).unwrap()
    }

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The first message of the nth run, as text.
    fn brief(&self, n: usize) -> String {
        let line = std::fs::read_to_string(self.out.join(format!("claude-stdin-{n}.txt")))
            .unwrap_or_default();
        if line.is_empty() {
            return String::new();
        }
        let value: Value = serde_json::from_str(&line).unwrap_or(Value::String(line));
        let mut text = String::new();
        collect_text(&value, &mut text);
        text
    }

    fn run_and_wait(&self, n: usize, agent: Option<&str>) {
        assert_eq!(self.run(agent).0, 202);
        self.wait_for("the run to start", |b| {
            !b.brief(n).is_empty() && b.state()["state"] == "ended"
        });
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

#[test]
fn the_same_agent_resumes_the_saved_session() {
    let board = Board::start();
    board.run_and_wait(0, None);
    board.run_and_wait(1, Some(&board.first));
    let brief = board.brief(1);
    assert!(brief.contains("Continue the work of board task"), "{brief}");
    assert!(!brief.contains("## What the earlier runs did"), "{brief}");
}

#[test]
fn another_agent_starts_a_new_session_with_the_earlier_work() {
    let board = Board::start();
    board.run_and_wait(0, None);
    board.run_and_wait(1, Some(&board.second));
    let brief = board.brief(1);
    assert!(brief.contains("# Work"), "{brief}");
    assert!(
        !brief.contains("Continue the work of board task"),
        "{brief}"
    );
    assert!(brief.contains("## What the earlier runs did"), "{brief}");
    // The card takes the chosen agent once the run is registered.
    let card = board.store.task(&board.project, board.card).unwrap();
    assert_eq!(card.agent_id.as_deref(), Some(board.second.as_str()));
    let history = board.history();
    assert!(
        history
            .iter()
            .any(|h| h.contains(&format!("belongs to {}", board.first))
                && h.contains(&format!("uses {}", board.second))),
        "{history:?}"
    );
}

#[test]
fn a_run_that_ended_with_unmet_conditions_is_resumed_with_them_named() {
    let board = Board::start();
    board.run_and_wait(0, None);
    board.wait_for("the run state to name the unmet conditions", |b| {
        b.state()["reason"] == "ended_unmet"
    });
    board.run_and_wait(1, None);
    let brief = board.brief(1);
    assert!(
        brief.contains("these acceptance conditions are not met yet"),
        "{brief}"
    );
    assert!(brief.contains("- AC-1: It works."), "{brief}");
    let history = board.history();
    assert!(
        history
            .iter()
            .any(|h| h.contains("acceptance conditions unmet (AC-1)")),
        "{history:?}"
    );
}

#[test]
fn an_agent_that_cannot_run_cards_is_refused_with_the_reason() {
    let board = Board::start();
    let register = |name: &str, roles: AgentRoles, tool: Option<&str>| {
        board
            .store
            .register_agent(&board.project, name, roles, tool, Utc::now())
            .unwrap()
            .id
    };
    let planner = register(
        "Planner",
        AgentRoles {
            planning: true,
            execution: false,
        },
        Some("claude-code"),
    );
    let toolless = register("Toolless", AgentRoles::BOTH, None);
    let (status, body) = board.run(Some(&planner));
    assert_eq!(status, 409, "{body}");
    assert!(
        body["error"]["reason"]
            .as_str()
            .unwrap()
            .contains("execution role")
    );
    let (status, body) = board.run(Some(&toolless));
    assert_eq!(status, 409, "{body}");
    assert!(
        body["error"]["reason"]
            .as_str()
            .unwrap()
            .contains("no tool")
    );
    let (status, body) = board.run(Some("A-99"));
    assert_eq!(status, 409, "{body}");
    assert!(
        body["error"]["reason"]
            .as_str()
            .unwrap()
            .contains("does not exist")
    );
    assert_eq!(board.state()["state"], "none", "nothing started");
}
