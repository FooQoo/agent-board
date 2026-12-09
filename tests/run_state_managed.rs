//! A card the board runs: `agboard ls` and `agboard show` derive its state from the scheduler's database,
//! and a state report from a session changes nothing and is not an error.

mod common;

use board_core::business::store::FileStore;
use board_core::system::store::RuntimeStore;
use common::{connect_default_agent, demo_project, json_ok, run_cli, run_cli_with_connection};
use rusqlite::Connection;

struct Board {
    home: tempfile::TempDir,
    project: String,
    conn: Connection,
}

/// The demo project (card 1: AI, Doing, idle) with one board run of card 1 that waits to start.
fn board() -> Board {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let project = FileStore::open(&home.path().join("shared"))
        .project_by_name("Demo")
        .unwrap()
        .id
        .to_string();
    let path = home.path().join("agboard.db");
    RuntimeStore::open(&path).unwrap();
    let conn = Connection::open(&path).unwrap();
    conn.execute(
        "INSERT INTO work_items (project_id, workspace, kind, title, rank, lane, phase)
         VALUES (?1, '/work', 'task', 'Card', 1, 'doing', 'ready')",
        [&project],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO board_runs (work_id, project_id, task_id) VALUES (1, ?1, 1)",
        [&project],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO scheduler_work (work_id, provider) VALUES (1, 'claude_code')",
        [],
    )
    .unwrap();
    Board {
        home,
        project,
        conn,
    }
}

impl Board {
    fn show(&self) -> serde_json::Value {
        json_ok(
            self.home.path(),
            &["--project", "Demo", "show", "1", "--json"],
        )["task"]
            .clone()
    }

    fn stored_state(&self) -> String {
        let file = self
            .home
            .path()
            .join("shared/projects")
            .join(&self.project)
            .join("tasks/1/task.json");
        let json: serde_json::Value =
            serde_json::from_str(&task_record::read_to_string(file).unwrap()).unwrap();
        json["agentStatus"].as_str().unwrap().to_owned()
    }
}

#[test]
fn a_queued_run_shows_idle_with_its_reason_in_show_and_ls() {
    let board = board();
    let task = board.show();
    assert_eq!(task["agentStatus"], "idle");
    assert_eq!(task["runState"]["reason"], "queued");
    assert_eq!(task["runState"]["source"], "scheduler");
    assert_eq!(task["runState"]["startable"], false);
    let (code, out, err) = run_cli(board.home.path(), &["--project", "Demo", "ls"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("[idle: queued]"), "{out}");
}

#[test]
fn a_stop_a_usage_limit_and_a_sign_in_show_paused_with_their_reason() {
    let board = board();
    board
        .conn
        .execute(
            "UPDATE scheduler_work SET waiting_reason = 'rate_limited', retry_at = 4000000000
             WHERE work_id = 1",
            [],
        )
        .unwrap();
    let task = board.show();
    assert_eq!(task["agentStatus"], "paused");
    assert_eq!(task["runState"]["reason"], "rate_limited");
    assert!(task["runState"]["retryAt"].as_str().is_some());
    let (_, out, _) = run_cli(board.home.path(), &["--project", "Demo", "ls"]);
    assert!(out.contains("[paused: rate_limited until "), "{out}");

    board
        .conn
        .execute(
            "UPDATE scheduler_work SET waiting_reason = 'auth_required', retry_at = NULL
             WHERE work_id = 1",
            [],
        )
        .unwrap();
    assert_eq!(board.show()["runState"]["reason"], "auth_required");

    board
        .conn
        .execute(
            "UPDATE scheduler_work SET waiting_reason = NULL WHERE work_id = 1",
            [],
        )
        .unwrap();
    board
        .conn
        .execute(
            "UPDATE board_runs SET stopped_at = 5, ended_at = 5, exit_code = 1 WHERE work_id = 1",
            [],
        )
        .unwrap();
    let task = board.show();
    assert_eq!(task["agentStatus"], "paused");
    assert_eq!(task["runState"]["reason"], "stopped_by_person");
    assert_eq!(task["runState"]["startable"], true);
}

#[test]
fn a_state_report_for_a_card_the_board_runs_changes_nothing_and_succeeds() {
    let board = board();
    let secret = connect_default_agent(board.home.path(), "Demo");
    for state in ["running", "paused", "idle"] {
        let (code, out, err) = run_cli_with_connection(
            board.home.path(),
            &secret,
            &[
                "--project",
                "Demo",
                "state",
                "1",
                state,
                "--actor",
                "ai",
                "--json",
            ],
        );
        assert_eq!(code, 0, "{state}: {err}");
        let json: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(json["managedByBoardRun"], true, "{out}");
    }
    assert_eq!(board.stored_state(), "idle");
    assert_eq!(board.show()["runState"]["reason"], "queued");
}

#[test]
fn a_card_the_board_does_not_run_keeps_the_state_a_session_reports() {
    let board = board();
    board.conn.execute("DELETE FROM board_runs", []).unwrap();
    let secret = connect_default_agent(board.home.path(), "Demo");
    let (code, out, err) = run_cli_with_connection(
        board.home.path(),
        &secret,
        &[
            "--project",
            "Demo",
            "state",
            "1",
            "running",
            "--actor",
            "ai",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{err}");
    assert!(!out.contains("managedByBoardRun"), "{out}");
    assert_eq!(board.stored_state(), "running");
    assert_eq!(board.show()["agentStatus"], "running");
}

#[test]
fn the_board_summary_and_the_command_line_show_the_same_state() {
    let board = board();
    let server = common::Running::start(board.home.path());
    let path = format!("/api/projects/{}/summary", board.project);
    // The server shows the state its sweep derived; wait for the first sweep.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let summary = loop {
        let summary = server.get(&path).json();
        let card = summary["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|task| task["id"] == 1)
            .cloned()
            .unwrap();
        if !card["runState"].is_null() || std::time::Instant::now() > deadline {
            break card;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    let shown = board.show();
    assert_eq!(summary["agentStatus"], shown["agentStatus"]);
    assert_eq!(summary["runState"]["reason"], "queued");
    assert_eq!(summary["runState"], shown["runState"]);
    server.stop();
}

/// The board's agent-status route and `agboard state` go through the same function, so a card the
/// board runs answers the same way: nothing changes, and the report succeeds.
#[test]
fn the_agent_status_route_answers_a_card_the_board_runs_like_the_command_line() {
    let board = board();
    let server = common::Running::start(board.home.path());
    let reply = server.write(
        "POST",
        &format!("/api/projects/{}/tasks/1/agent-status", board.project),
        Some(r#"{"agentStatus":"running"}"#),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.json()["managedByBoardRun"], true, "{}", reply.body);
    assert_eq!(reply.json()["changed"], false, "{}", reply.body);
    server.stop();
    assert_eq!(board.stored_state(), "idle");
}

#[path = "support/task_record.rs"]
mod task_record;
