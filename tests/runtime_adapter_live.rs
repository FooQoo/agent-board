//! A card whose provider is driven by our own ACP agent, which is the only way a built-in
//! provider runs: the
//! board starts its own binary as `agboard acp codex` or `agboard acp claude`, which drives a fake of
//! the provider's CLI (`tests/fixtures/fake_codex_app_server.py`, `fake_claude.py`). The
//! agent forwards the CLI's approval request to the board's ACP client, whose policy table
//! decides; the fake logs the answer it got. Each test runs in its own process, so the
//! environment changes are private.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use chrono::Utc;
use common::Running;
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

    /// The variable that names the CLI, the fake, the variable that scripts its turn, and the
    /// one that makes it log what it reads.
    fn settings(self) -> [&'static str; 4] {
        match self {
            Self::Codex => [
                "AGBOARD_CODEX_PATH",
                "fake_codex_app_server.py",
                "FAKE_CODEX_TURN",
                "FAKE_CODEX_LOG",
            ],
            Self::Claude => [
                "AGBOARD_CLAUDE_PATH",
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
    fn start(provider: Provider, turn: &str) -> Board {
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
            .assign_task_agent(
                &project,
                card,
                Some(&agent.id),
                &board_core::system::runs::state::overlay_tasks,
                Utc::now(),
            )
            .unwrap();
        store
            .move_work_task_for_user(&project, card, Column::Doing, human(), Utc::now())
            .unwrap();
        let log = home.path().join("cli.log");
        let [path_var, fake, turn_var, log_var] = provider.settings();
        let fake = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(fake);
        // SAFETY: nextest runs each test in its own process.
        unsafe {
            std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard"));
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

    /// The usage kept for an attempt: input, output, cache reads, cache writes, thought, and the
    /// cost with its currency.
    #[allow(clippy::type_complexity)]
    fn usage(&self, attempt: i64) -> Option<(i64, i64, i64, i64, i64, Option<(f64, String)>)> {
        let db = rusqlite::Connection::open(self.home.path().join("agboard.db")).unwrap();
        db.query_row(
            "SELECT input_tokens, output_tokens, cache_read_tokens, cache_write_tokens,
                    thought_tokens, cost_amount, cost_currency
             FROM attempt_usage WHERE attempt_id = ?1",
            [attempt],
            |row| {
                let amount: Option<f64> = row.get(5)?;
                let currency: Option<String> = row.get(6)?;
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    amount.zip(currency),
                ))
            },
        )
        .ok()
    }

    fn cli_log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }
}

fn the_clients_table_decides_what_the_cli_asked(provider: Provider, command: &str, allowed: bool) {
    let board = Board::start(provider, &format!("run:{command}"));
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
    // A denied tool is recorded on the run, as for any other provider.
    assert_eq!(run.to_string().contains("Bash"), !allowed, "{run}");
    // The raw conversation is kept in the attempt's log, marked as ACP.
    let attempt = board.home.path().join("agboard-logs/attempt-1.jsonl");
    let kept = std::fs::read_to_string(attempt).unwrap();
    assert!(
        kept.starts_with(r#"{"board":"acp-log","version":1}"#),
        "{kept}"
    );
    assert!(kept.contains("session/request_permission"), "{kept}");
}

fn a_usage_limit_is_a_rate_limit_not_a_failure(provider: Provider) {
    let board = Board::start(provider, "limit");
    assert_eq!(board.start_run(), 202);
    board.wait_for("the run to be limited", |b| {
        let run = b.run_state();
        run["state"] == "queued" && run["endedAt"].is_i64()
    });
    // The turn was refused before the model ran: the attempt reported no usage, and has none.
    assert_eq!(board.usage(1), None);
}

/// The fakes report the totals of the real CLIs: Claude the process's tokens and cost, Codex
/// the thread's tokens with the cached input inside the input.
fn the_usage_of_the_run_is_recorded(provider: Provider) {
    let board = Board::start(provider, "hello");
    assert_eq!(board.start_run(), 202);
    board.wait_for("the run to end", |b| b.run_state()["endedAt"].is_i64());
    let expected = match provider {
        Provider::Claude => (10, 5, 100, 20, 1, Some((0.01, "USD".to_owned()))),
        Provider::Codex => (20, 10, 100, 0, 1, None),
    };
    assert_eq!(board.usage(1), Some(expected));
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
    codex_the_usage_of_the_run_is_recorded: the_usage_of_the_run_is_recorded(Provider::Codex);
    claude_an_allowed_command_is_accepted:
        the_clients_table_decides_what_the_cli_asked(Provider::Claude, "cargo test", true);
    claude_a_command_outside_the_table_is_denied:
        the_clients_table_decides_what_the_cli_asked(Provider::Claude, "git push --force origin x", false);
    claude_usage_limit_is_a_rate_limit: a_usage_limit_is_a_rate_limit_not_a_failure(Provider::Claude);
    claude_the_usage_of_the_run_is_recorded: the_usage_of_the_run_is_recorded(Provider::Claude);
}
