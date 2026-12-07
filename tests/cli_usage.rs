//! The usage `agboard ls --json` and `agboard show` report for a card, read from the run
//! database. Each test runs the real binary against a temporary data area.

mod common;

use board_core::system::store::RuntimeStore;
use common::{demo_project, json_ok, run_cli};
use rusqlite::{Connection, params};

/// Two runs of card 1: the first reported what it used, the second nothing.
fn record_runs(home: &std::path::Path) {
    let project = json_ok(home, &["project", "ls", "--json"])["projects"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let database = home.join("agboard.db");
    RuntimeStore::open(&database).unwrap();
    let db = Connection::open(&database).unwrap();
    for run in 0..2 {
        db.execute(
            "INSERT INTO work_items (project_id, workspace, kind, title, rank, lane, phase)
             VALUES (?1, '/ws', 'task', 'Card', 1, 'done', 'completed')",
            [&project],
        )
        .unwrap();
        let work = db.last_insert_rowid();
        db.execute(
            "INSERT INTO board_runs (work_id, project_id, task_id) VALUES (?1, ?2, 1)",
            params![work, project],
        )
        .unwrap();
        db.execute(
            "INSERT INTO sessions (work_id, phase, provider) VALUES (?1, 'execution', 'codex')",
            [work],
        )
        .unwrap();
        let session = db.last_insert_rowid();
        db.execute(
            "INSERT INTO attempts (session_id, epoch, state, owner_token)
             VALUES (?1, 1, 'finished', 'tok')",
            [session],
        )
        .unwrap();
        if run == 0 {
            let attempt = db.last_insert_rowid();
            db.execute(
                "INSERT INTO attempt_usage (attempt_id, input_tokens, output_tokens,
                     cache_read_tokens, cache_write_tokens, thought_tokens, cost_amount,
                     cost_currency, updated_at)
                 VALUES (?1, 100, 20, 10, 1, 0, 0.5, 'USD', 1)",
                [attempt],
            )
            .unwrap();
        }
    }
}

#[test]
fn ls_json_gives_every_task_its_usage_and_null_when_nothing_ran() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let before = json_ok(home.path(), &["--project", "Demo", "ls", "--json"]);
    assert!(before["tasks"][0]["usage"].is_null());

    record_runs(home.path());
    let after = json_ok(home.path(), &["--project", "Demo", "ls", "--json"]);
    let usage = &after["tasks"][0]["usage"];
    assert_eq!(usage["tokens"]["input"], 100);
    assert_eq!(usage["tokens"]["total"], 131);
    assert_eq!(usage["costs"][0]["currency"], "USD");
    assert_eq!(usage["recordedAttempts"], 1);
    assert_eq!(usage["unrecordedAttempts"], 1);
}

#[test]
fn show_adds_the_usage_in_json_and_a_text_section() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let plain = json_ok(home.path(), &["--project", "Demo", "show", "1", "--json"]);
    assert!(plain["usage"].is_null());
    assert_eq!(plain["usageByRun"], serde_json::json!([]));
    let (_, text, _) = run_cli(home.path(), &["--project", "Demo", "show", "1"]);
    assert!(!text.contains("Usage:"));

    record_runs(home.path());
    let shown = json_ok(home.path(), &["--project", "Demo", "show", "1", "--json"]);
    assert_eq!(shown["usage"]["tokens"]["output"], 20);
    let runs = shown["usageByRun"].as_array().unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0]["run"], 1);
    assert_eq!(runs[0]["usage"]["tokens"]["input"], 100);
    assert!(runs[1]["usage"].is_null());

    let (code, text, err) = run_cli(home.path(), &["--project", "Demo", "show", "1"]);
    assert_eq!(code, 0, "{err}");
    assert!(text.contains("Usage:"), "{text}");
    assert!(text.contains("131 tokens (input 100, output 20, cache read 10, cache write 1)"));
    assert!(text.contains("cost 0.5 USD"), "{text}");
    assert!(text.contains("Run 2: not recorded"), "{text}");
}
