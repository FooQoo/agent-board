//! A card whose provider is driven over the Agent Client Protocol (`RAP_DRIVER_CODEX=acp`): the
//! board starts the adapter, opens a session, sends the task as the first prompt, steers a note
//! into the running turn, answers permission requests from its allowed-tools table, stops a
//! turn with `session/cancel`, and resumes the saved session with `session/resume`. The
//! adapter is `tests/fixtures/fake_acp_agent.py`, a scripted stand-in that records what it
//! receives. Each test runs in its own process, so the environment changes are private.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::Utc;
use common::{Running, multipart};
use remote_agent_project::domain::{
    Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState,
};
use remote_agent_project::file_store::FileStore;
use serde_json::Value;

/// The provider a test drives: the agent's tool, and the variables that select and locate its
/// ACP adapter.
#[derive(Clone, Copy)]
enum Provider {
    Codex,
    Claude,
}

impl Provider {
    fn tool(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude-code",
        }
    }

    fn variables(self) -> (&'static str, &'static str) {
        match self {
            Self::Codex => ("RAP_DRIVER_CODEX", "RAP_ACP_CODEX_PATH"),
            Self::Claude => ("RAP_DRIVER_CLAUDE", "RAP_ACP_CLAUDE_PATH"),
        }
    }

    /// The requests that open the session, before the first prompt. Claude's adapter takes its
    /// permission mode with `session/set_mode`; Codex's takes it from its environment.
    fn opening(self, resume: bool) -> Vec<&'static str> {
        let open = if resume {
            "session/resume"
        } else {
            "session/new"
        };
        match self {
            Self::Codex => vec!["initialize", open, "session/prompt"],
            Self::Claude => vec!["initialize", open, "session/set_mode", "session/prompt"],
        }
    }

    /// What the adapter reads from its environment to pick the sandbox.
    fn env_file(self) -> &'static str {
        match self {
            Self::Codex => "INITIAL_AGENT_MODE=workspace-write\n",
            Self::Claude => "INITIAL_AGENT_MODE=\n",
        }
    }

    /// Where the first prompt is in the requests, and the request before it.
    fn prompt_at(self) -> usize {
        self.opening(false).len() - 1
    }
}

struct Board {
    _home: tempfile::TempDir,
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
    /// `mode` is the fake adapter's script; `steering` whether it offers `_session/steering`.
    fn start(provider: Provider, mode: &str, steering: bool, commands: &str) -> Board {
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
                remote_agent_project::file_store::AgentRoles::NONE,
                Some(provider.tool()),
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
            .assign_task_agent(&project, card, Some(&agent.id), Utc::now())
            .unwrap();
        store
            .move_work_task_for_user(&project, card, Column::Doing, human(""), Utc::now())
            .unwrap();
        let out = home.path().join("out");
        std::fs::create_dir(&out).unwrap();
        let adapter =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_acp_agent.py");
        let (driver, path) = provider.variables();
        unsafe {
            std::env::set_var(driver, "acp");
            std::env::set_var(path, &adapter);
            std::env::set_var("FAKE_ACP_OUT", &out);
            std::env::set_var("FAKE_ACP_MODE", mode);
            std::env::set_var("FAKE_ACP_STEERING", if steering { "1" } else { "0" });
            std::env::set_var("FAKE_ACP_COMMANDS", commands);
        }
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

    fn post(&self, tail: &str) -> (u16, Value) {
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

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {what}: run {}, rpc {}, answers {}, log {}",
                self.run_state(),
                self.read("rpc-1.log"),
                self.read("answers-1.log"),
                self.board_log()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn rpc(&self, n: u32) -> Vec<Value> {
        self.read(&format!("rpc-{n}.log"))
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.out.join(name)).unwrap_or_default()
    }

    /// The raw conversation the board kept for the first attempt.
    fn board_log(&self) -> String {
        let path = self._home.path().join("rap-logs/attempt-1.jsonl");
        std::fs::read_to_string(path).unwrap_or_default()
    }
}

fn methods(lines: &[Value]) -> Vec<String> {
    lines
        .iter()
        .filter_map(|l| l["method"].as_str().map(str::to_owned))
        .collect()
}

fn a_note_steers_the_running_turn_and_a_later_note_resumes_the_session(provider: Provider) {
    let board = Board::start(provider, "steer", true, "");
    assert_eq!(board.post("run").0, 202);
    board.wait_for("the first turn", |b| b.out.join("started-1").exists());
    // The child is the adapter itself, with no arguments, in the sandbox mode of its phase.
    assert_eq!(board.read("args-1.txt"), "");
    assert_eq!(board.read("env-1.txt"), provider.env_file());
    let rpc = board.rpc(1);
    assert_eq!(methods(&rpc), provider.opening(false));
    if let Provider::Claude = provider {
        // The adapter runs in the permission mode of an execution session.
        assert_eq!(rpc[2]["params"]["modeId"], "acceptEdits");
    }
    assert!(
        rpc[provider.prompt_at()]["params"]["prompt"][0]["text"]
            .as_str()
            .unwrap()
            .contains("do it")
    );
    board.wait_for("the session id to be saved", |b| {
        b.run_state()["session"]["nativeId"] == "acp-sess-1"
    });

    let (status, body) = board.send("Use the new API.");
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["request"]["delivery"]["way"], "live", "{body}");
    let rpc = board.rpc(1);
    let steer = rpc.last().unwrap();
    assert_eq!(steer["method"], "_session/steering");
    assert_eq!(steer["params"]["sessionId"], "acp-sess-1");
    assert_eq!(
        steer["params"]["_meta"]["steering"]["idleBehavior"],
        "promptRequired"
    );
    assert!(
        steer["params"]["prompt"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Use the new API.")
    );

    // The turn ended and nothing more was sent: stdin closes, the adapter exits, and the run
    // counts as done.
    board.wait_for("stdin to close", |b| b.out.join("closed-1").exists());
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    assert_eq!(board.run_state()["exitCode"], 0);
    // The raw conversation is kept in the attempt's log, marked as ACP.
    let log = board.board_log();
    assert!(log.starts_with(r#"{"rap":"acp-log","version":1}"#), "{log}");
    assert!(log.contains("_session/steering"), "{log}");
    assert!(log.contains("session/update"), "{log}");

    // A note after the end resumes the saved session.
    let (status, body) = board.send("After the end.");
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["request"]["delivery"]["way"], "resume", "{body}");
    board.wait_for("the resumed turn", |b| b.out.join("started-2").exists());
    let rpc = board.rpc(2);
    assert_eq!(methods(&rpc), provider.opening(true));
    assert_eq!(rpc[1]["params"]["sessionId"], "acp-sess-1");
    assert!(
        rpc[provider.prompt_at()]["params"]["prompt"][0]["text"]
            .as_str()
            .unwrap()
            .contains("After the end.")
    );
}

fn stopping_a_run_cancels_the_turn_and_a_later_note_resumes_the_session(provider: Provider) {
    let board = Board::start(provider, "steer", true, "");
    assert_eq!(board.post("run").0, 202);
    board.wait_for("the first turn", |b| b.out.join("started-1").exists());
    board.wait_for("the session id to be saved", |b| {
        b.run_state()["session"]["nativeId"] == "acp-sess-1"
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
    assert_eq!(body["task"]["agentStatus"], "paused");
    assert!(methods(&board.rpc(1)).contains(&"session/cancel".to_owned()));
    board.wait_for("stdin to close", |b| b.out.join("closed-1").exists());
    // No retry follows the stop.
    std::thread::sleep(Duration::from_millis(2500));
    assert!(!board.out.join("rpc-2.log").exists());

    let (status, body) = board.send("Carry on.");
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["request"]["delivery"]["way"], "resume", "{body}");
    board.wait_for("the resumed turn", |b| b.out.join("started-2").exists());
    assert_eq!(board.rpc(2)[1]["method"], "session/resume");
}

fn permission_requests_are_answered_from_the_allowed_tools_table(provider: Provider) {
    let board = Board::start(
        provider,
        "perm",
        true,
        "cargo test\ngit push --force\ngit status",
    );
    assert_eq!(board.post("run").0, 202);
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    let answers = board.read("answers-1.log");
    let lines: Vec<&str> = answers.lines().collect();
    assert_eq!(lines.len(), 3, "{answers}");
    assert!(lines[0].starts_with("cargo test =>") && lines[0].contains("allow-once"));
    assert!(lines[1].starts_with("git push --force =>") && lines[1].contains("\"reject\""));
    assert!(lines[2].starts_with("git status =>") && lines[2].contains("allow-once"));
    let run = board.run_state();
    assert!(
        run.to_string().contains("Bash"),
        "denied tool recorded: {run}"
    );
    // The agent is told once what was denied and what it may run instead, in a turn of its own.
    let log = board.board_log();
    let told = log
        .lines()
        .filter(|l| {
            l.contains("session/prompt") && l.contains("The board denied some of your requests")
        })
        .count();
    assert_eq!(told, 1, "{log}");
    // The run did nothing but meet a denial: no commit and no progress record. It is not a
    // finished run, and its log and the card's history say what was denied and why.
    assert_eq!(run["exitCode"], 1, "{run}");
    assert!(
        log.contains("The run stopped because the board denied a request"),
        "{log}"
    );
    let task = std::fs::read_to_string(board._home.path().join(format!(
        "shared/projects/{}/tasks/{}/TASK.md",
        board.project, board.card
    )))
    .unwrap();
    assert!(
        task.contains("The run stopped because the board denied a request")
            && task.contains("git push --force"),
        "{task}"
    );
}

fn a_usage_limit_in_a_turn_is_a_rate_limit_not_a_failure(provider: Provider) {
    let board = Board::start(provider, "limit", true, "");
    assert_eq!(board.post("run").0, 202);
    // The run is queued again for later, not retried at once.
    board.wait_for("the run to be limited", |b| {
        b.run_state()["state"] == "queued" && b.run_state()["endedAt"].is_i64()
    });
    std::thread::sleep(Duration::from_millis(2500));
    assert!(!board.out.join("rpc-2.log").exists());
}

fn an_adapter_without_steering_leaves_the_note_for_the_hook(provider: Provider) {
    let board = Board::start(provider, "steer", false, "");
    assert_eq!(board.post("run").0, 202);
    board.wait_for("the first turn", |b| b.out.join("started-1").exists());
    board.wait_for("the session id to be saved", |b| {
        b.run_state()["session"]["nativeId"] == "acp-sess-1"
    });
    let (status, body) = board.send("Use the new API.");
    assert_eq!(status, 201, "{body}");
    assert_ne!(body["request"]["delivery"]["way"], "live", "{body}");
    assert!(!methods(&board.rpc(1)).contains(&"_session/steering".to_owned()));
}

/// One test of each scenario per provider; each runs in its own process.
macro_rules! scenarios {
    ($($name:ident: $scenario:ident($provider:expr);)*) => {
        $(#[test] fn $name() { $scenario($provider); })*
    };
}

scenarios! {
    codex_steers_a_note_and_resumes: a_note_steers_the_running_turn_and_a_later_note_resumes_the_session(Provider::Codex);
    codex_stop_cancels_the_turn: stopping_a_run_cancels_the_turn_and_a_later_note_resumes_the_session(Provider::Codex);
    codex_permissions_follow_the_table: permission_requests_are_answered_from_the_allowed_tools_table(Provider::Codex);
    codex_usage_limit_is_a_rate_limit: a_usage_limit_in_a_turn_is_a_rate_limit_not_a_failure(Provider::Codex);
    codex_without_steering_leaves_the_note: an_adapter_without_steering_leaves_the_note_for_the_hook(Provider::Codex);
    claude_steers_a_note_and_resumes: a_note_steers_the_running_turn_and_a_later_note_resumes_the_session(Provider::Claude);
    claude_stop_cancels_the_turn: stopping_a_run_cancels_the_turn_and_a_later_note_resumes_the_session(Provider::Claude);
    claude_permissions_follow_the_table: permission_requests_are_answered_from_the_allowed_tools_table(Provider::Claude);
    claude_usage_limit_is_a_rate_limit: a_usage_limit_in_a_turn_is_a_rate_limit_not_a_failure(Provider::Claude);
    claude_without_steering_leaves_the_note: an_adapter_without_steering_leaves_the_note_for_the_hook(Provider::Claude);
}
