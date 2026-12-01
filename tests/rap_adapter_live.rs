//! A card whose provider is driven by our own ACP agent (`RAP_DRIVER_<PROVIDER>=rap`): the
//! board starts its own binary as `rap acp codex` or `rap acp claude`, which drives a fake of
//! the provider's CLI (`tests/fixtures/fake_codex_app_server.py`, `fake_claude.py`). The
//! agent forwards the CLI's approval request to the board's ACP client, whose policy table
//! decides; the fake logs the answer it got. Each test runs in its own process, so the
//! environment changes are private.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::Utc;
use common::Running;
use remote_agent_project::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use remote_agent_project::file_store::FileStore;
use serde_json::Value;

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

    /// The variable that selects the driver, the one that names the CLI, the fake, the
    /// variable that scripts its turn, and the one that makes it log what it reads.
    fn settings(self) -> [&'static str; 5] {
        match self {
            Self::Codex => [
                "RAP_DRIVER_CODEX",
                "RAP_CODEX_PATH",
                "fake_codex_app_server.py",
                "FAKE_CODEX_TURN",
                "FAKE_CODEX_LOG",
            ],
            Self::Claude => [
                "RAP_DRIVER_CLAUDE",
                "RAP_CLAUDE_PATH",
                "fake_claude.py",
                "FAKE_CLAUDE_TURN",
                "FAKE_CLAUDE_LOG",
            ],
        }
    }
}

struct Board {
    home: tempfile::TempDir,
    log: PathBuf,
    server: Running,
    project: ProjectId,
    card: i64,
}

fn human() -> ChangeContext {
    ChangeContext {
        actor: Actor::Human,
        reason: String::new(),
    }
}

impl Board {
    /// A card in Doing for `provider`, whose CLI does `turn` (see the fakes).
    fn start(provider: Provider, driver: &str, turn: &str) -> Board {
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
            .move_work_task_for_user(&project, card, Column::Doing, human(), Utc::now())
            .unwrap();
        let log = home.path().join("cli.log");
        let [driver_var, path_var, fake, turn_var, log_var] = provider.settings();
        let fake = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(fake);
        // SAFETY: nextest runs each test in its own process.
        unsafe {
            std::env::set_var(driver_var, driver);
            std::env::set_var("RAP_ACP_SELF", env!("CARGO_BIN_EXE_rap"));
            std::env::set_var(path_var, fake);
            std::env::set_var(turn_var, turn);
            std::env::set_var(log_var, &log);
        }
        let server = Running::start(home.path());
        Board {
            home,
            log,
            server,
            project,
            card,
        }
    }

    fn run_url(&self) -> String {
        format!("/api/projects/{}/tasks/{}/run", self.project, self.card)
    }

    fn run_state(&self) -> Value {
        serde_json::from_str(&self.server.get(&self.run_url()).body).unwrap()
    }

    /// Start the card's run; the status of the reply.
    fn start_run(&self) -> u16 {
        self.server
            .write("POST", &self.run_url(), Some("{}"))
            .status
    }

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {what}: run {}, cli log {}",
                self.run_state(),
                self.cli_log()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn cli_log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }
}

fn the_clients_table_decides_what_the_cli_asked(provider: Provider, command: &str, allowed: bool) {
    let board = Board::start(provider, "rap", &format!("run:{command}"));
    assert_eq!(board.start_run(), 202);
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    let run = board.run_state();
    // The fake CLI only runs the one command: a run that met a denial and left no commit or
    // progress record is not finished.
    let exit = if allowed { 0 } else { 1 };
    assert_eq!(run["exitCode"], exit, "{run}");
    let log = board.cli_log();
    let answer = match provider {
        Provider::Codex => log
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .find(|m| m["id"] == 900 && m.get("method").is_none())
            .map(|m| m["result"]["decision"].as_str().unwrap().to_owned()),
        Provider::Claude => log
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .find(|m| m["type"] == "control_response" && m["response"]["request_id"] == "cr1")
            .map(|m| {
                m["response"]["response"]["behavior"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            }),
    };
    let expected = match (provider, allowed) {
        (Provider::Codex, true) => "accept",
        (Provider::Codex, false) => "decline",
        (Provider::Claude, true) => "allow",
        (Provider::Claude, false) => "deny",
    };
    assert_eq!(answer.as_deref(), Some(expected), "{log}");
    // A denied tool is recorded on the run, as for any other driver.
    assert_eq!(run.to_string().contains("Bash"), !allowed, "{run}");
    // The raw conversation is kept in the attempt's log, marked as ACP.
    let attempt = board.home.path().join("rap-logs/attempt-1.jsonl");
    let kept = std::fs::read_to_string(attempt).unwrap();
    assert!(
        kept.starts_with(r#"{"rap":"acp-log","version":1}"#),
        "{kept}"
    );
    assert!(kept.contains("session/request_permission"), "{kept}");
}

fn a_usage_limit_is_a_rate_limit_not_a_failure(provider: Provider) {
    let board = Board::start(provider, "rap", "limit");
    assert_eq!(board.start_run(), 202);
    board.wait_for("the run to be limited", |b| {
        let run = b.run_state();
        run["state"] == "queued" && run["endedAt"].is_i64()
    });
}

fn the_legacy_driver_starts_the_cli_itself(provider: Provider) {
    // The CLI is found on PATH by its own name, as the hand-written driver starts it; the
    // fake stands in for it there. Nothing of ours (no agent) is started.
    let bin = tempfile::tempdir().unwrap();
    let [_, _, fake, ..] = provider.settings();
    let (name, flag) = match provider {
        Provider::Codex => ("codex", "app-server"),
        Provider::Claude => ("claude", "--input-format"),
    };
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fake);
    std::os::unix::fs::symlink(&script, bin.path().join(name)).unwrap();
    let path = std::env::var("PATH").unwrap_or_default();
    // SAFETY: nextest runs each test in its own process.
    unsafe { std::env::set_var("PATH", format!("{}:{path}", bin.path().display())) };
    let board = Board::start(provider, "legacy", "echo");
    assert_eq!(board.start_run(), 202);
    board.wait_for("the CLI to be started", |b| !b.cli_log().is_empty());
    let first = board
        .cli_log()
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned();
    match provider {
        // The fake Claude logs its arguments first: the legacy driver's, not the agent's.
        Provider::Claude => assert!(!first.contains("--permission-prompt-tool"), "{first}"),
        // The fake app-server logs what it reads: the legacy client names itself `rap`.
        Provider::Codex => assert!(!first.contains("rap-acp-codex"), "{first}"),
    }
    assert!(
        first.contains(flag) || first.contains("initialize"),
        "{first}"
    );
}

macro_rules! scenarios {
    ($($name:ident: $body:expr;)*) => {
        $(#[test] fn $name() { $body })*
    };
}

scenarios! {
    codex_an_allowed_command_is_accepted:
        the_clients_table_decides_what_the_cli_asked(Provider::Codex, "cargo test", true);
    codex_a_command_outside_the_table_is_declined:
        the_clients_table_decides_what_the_cli_asked(Provider::Codex, "git push --force origin x", false);
    codex_usage_limit_is_a_rate_limit: a_usage_limit_is_a_rate_limit_not_a_failure(Provider::Codex);
    codex_legacy_starts_the_cli_itself: the_legacy_driver_starts_the_cli_itself(Provider::Codex);
    claude_an_allowed_command_is_accepted:
        the_clients_table_decides_what_the_cli_asked(Provider::Claude, "cargo test", true);
    claude_a_command_outside_the_table_is_denied:
        the_clients_table_decides_what_the_cli_asked(Provider::Claude, "git push --force origin x", false);
    claude_usage_limit_is_a_rate_limit: a_usage_limit_is_a_rate_limit_not_a_failure(Provider::Claude);
    claude_legacy_starts_the_cli_itself: the_legacy_driver_starts_the_cli_itself(Provider::Claude);
}
