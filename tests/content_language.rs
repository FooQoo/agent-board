//! Text an agent writes follows the language saved in the settings: a write in the other
//! language is refused before anything is stored, and the corrected retry is stored once.

mod common;

use serde_json::Value;
use std::path::Path;

fn save_language(home: &Path, locale: &str) {
    let dir = home.join(".internal");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("preferences.json"),
        format!(
            r#"{{"formatVersion":1,"revision":1,"locale":"{locale}","theme":{{"mode":"light","accent":"blue"}}}}"#
        ),
    )
    .unwrap();
}

fn board() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    common::demo_project(home.path());
    home
}

fn run(home: &Path, args: &[&str]) -> (i32, String, String) {
    common::run_cli(home, &[&["--project", "Demo", "--json"], args].concat())
}

fn ok(home: &Path, args: &[&str]) -> Value {
    let (code, out, err) = run(home, args);
    assert_eq!(code, 0, "{args:?} failed: {err}");
    serde_json::from_str(&out).unwrap()
}

/// Run a command that must be refused for its language; returns the error object.
fn refused(home: &Path, args: &[&str]) -> Value {
    let (code, _out, err) = run(home, args);
    assert_eq!(code, 2, "{args:?}: {err}");
    let value: Value = serde_json::from_str(&err).unwrap();
    assert_eq!(value["error"]["code"], "content_language_mismatch", "{err}");
    value["error"].clone()
}

fn task_count(home: &Path) -> usize {
    ok(home, &["ls"])["tasks"].as_array().unwrap().len()
}

fn add_ai(home: &Path, title: &str) -> (i32, String, String) {
    run(
        home,
        &[
            "add",
            title,
            "--assignee",
            "ai",
            "--actor",
            "ai",
            "--backlog",
        ],
    )
}

#[test]
fn a_japanese_board_refuses_english_agent_text_and_stores_the_retry_once() {
    let home = board();
    save_language(home.path(), "ja");
    let before = task_count(home.path());
    let error = refused(
        home.path(),
        &[
            "add",
            "Fix the login page on Safari",
            "--assignee",
            "ai",
            "--actor",
            "ai",
        ],
    );
    let reason = error["reason"].as_str().unwrap();
    assert!(reason.contains("Japanese"), "{reason}");
    assert!(reason.contains("Fix the login page on Safari"), "{reason}");
    assert!(reason.contains("run the command again"), "{reason}");
    assert_eq!(task_count(home.path()), before);
    let (code, _, err) = add_ai(home.path(), "Safari のログイン画面を直す");
    assert_eq!(code, 0, "{err}");
    assert_eq!(task_count(home.path()), before + 1);
}

#[test]
fn an_english_board_refuses_japanese_agent_text_and_stores_the_retry_once() {
    let home = board();
    save_language(home.path(), "en");
    let before = task_count(home.path());
    let error = refused(
        home.path(),
        &[
            "add",
            "ログイン画面を直す",
            "--assignee",
            "ai",
            "--actor",
            "ai",
        ],
    );
    assert!(error["reason"].as_str().unwrap().contains("English"));
    assert_eq!(task_count(home.path()), before);
    let (code, _, err) = add_ai(home.path(), "Fix the login page");
    assert_eq!(code, 0, "{err}");
    assert_eq!(task_count(home.path()), before + 1);
}

#[test]
fn changing_the_setting_changes_what_is_accepted() {
    let home = board();
    save_language(home.path(), "en");
    assert_eq!(add_ai(home.path(), "Fix the login page on Safari").0, 0);
    refused(
        home.path(),
        &[
            "add",
            "ログイン画面を直す",
            "--assignee",
            "ai",
            "--actor",
            "ai",
        ],
    );
    save_language(home.path(), "ja");
    assert_eq!(add_ai(home.path(), "ログイン画面を直す").0, 0);
    refused(
        home.path(),
        &[
            "add",
            "Fix the login page on Safari",
            "--assignee",
            "ai",
            "--actor",
            "ai",
        ],
    );
}

#[test]
fn nothing_is_checked_without_a_saved_language() {
    let home = board();
    assert_eq!(add_ai(home.path(), "Fix the login page on Safari").0, 0);
    assert_eq!(add_ai(home.path(), "ログイン画面を直す").0, 0);
}

#[test]
fn human_text_and_existing_text_are_not_checked() {
    let home = board();
    save_language(home.path(), "ja");
    let (code, _, err) = run(
        home.path(),
        &[
            "add",
            "Fix the login page on Safari",
            "--desc=---\nacceptance:\n  - id: AC-1\n    text: The login page is shown on Safari\n    done: false\n---\n\nA body written by a person in English.\n",
            "--assignee",
            "ai",
            "--actor",
            "human",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let id = ok(home.path(), &["ls"])["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_i64().unwrap())
        .max()
        .unwrap()
        .to_string();
    // The old English lines stay; a new Japanese line passes.
    let kept = "---\nacceptance:\n  - id: AC-1\n    text: The login page is shown on Safari\n    done: false\n---\n\nA body written by a person in English.\n日本語の行を追加した。\n";
    ok(home.path(), &["edit", &id, &format!("--desc={kept}")]);
    // A new English line is refused, and the stored task is unchanged.
    let bad = format!("{kept}A new English line about the login page.\n");
    refused(home.path(), &["edit", &id, &format!("--desc={bad}")]);
    let shown = ok(home.path(), &["show", &id]);
    assert!(
        !shown["task"]["description"]
            .as_str()
            .unwrap()
            .contains("A new English line")
    );
}

#[test]
fn quotes_code_and_names_pass() {
    let home = board();
    save_language(home.path(), "ja");
    let reason = "「Fix the login page」 という文言で `cargo build` を確認した。Playwright と GitHub Actions も使った";
    let secret = common::connect_default_agent(home.path(), "Demo");
    let write = |reason: &str| {
        let (code, _, err) = common::run_cli_with_connection(
            home.path(),
            &secret,
            &[
                "--project",
                "Demo",
                "history",
                "add",
                "1",
                "--reason",
                reason,
            ],
        );
        assert_eq!(code, 0, "{err}");
    };
    write(reason);
    save_language(home.path(), "en");
    write("Checked the label \"ユーザー設定\" and `agboard progress`");
}

#[test]
fn every_agent_write_is_checked() {
    let home = board();
    save_language(home.path(), "ja");
    let english = "Fix the login page on Safari";
    let ask = format!(
        r#"{{"questions":[{{"body":"{english}","choices":[{{"id":"a","label":"はい"}},{{"id":"b","label":"いいえ"}}]}}]}}"#
    );
    refused(
        home.path(),
        &[
            "message",
            "ask",
            "--actor",
            "ai",
            "--questions-json",
            &ask,
            "--no-wait",
        ],
    );
    let label = r#"{"questions":[{"body":"どちらにしますか","choices":[{"id":"a","label":"Use the first plan please"},{"id":"b","label":"いいえ"}]}]}"#;
    refused(
        home.path(),
        &[
            "message",
            "ask",
            "--actor",
            "ai",
            "--questions-json",
            label,
            "--no-wait",
        ],
    );
    refused(home.path(), &["history", "add", "1", "--reason", english]);
    refused(
        home.path(),
        &[
            "state", "1", "running", "--actor", "ai", "--reason", english,
        ],
    );
    refused(
        home.path(),
        &["result", "add", "1", "--summary", english, "--actor", "ai"],
    );
    refused(
        home.path(),
        &[
            "result",
            "add",
            "1",
            "--title",
            english,
            "--summary",
            "完了",
            "--actor",
            "ai",
        ],
    );
    refused(home.path(), &["edit", "1", "--title", english]);
    refused(
        home.path(),
        &["epic", "add", "login", "--name", english, "--actor", "ai"],
    );
    ok(
        home.path(),
        &[
            "epic",
            "add",
            "login",
            "--name",
            "ログイン",
            "--actor",
            "ai",
        ],
    );
    refused(
        home.path(),
        &[
            "epic",
            "edit",
            "LOGIN",
            "--document",
            "A document written in English only.",
        ],
    );
    // The same texts from a person pass.
    ok(
        home.path(),
        &[
            "epic", "add", "human", "--name", english, "--actor", "human",
        ],
    );
    assert_eq!(
        ok(home.path(), &["message", "ls"])["messages"]
            .as_array()
            .map_or(0, Vec::len),
        0
    );
}

#[test]
fn the_progress_table_carries_the_saved_language_english_included() {
    let home = board();
    let locale = |home: &Path| ok(home, &["progress"])["locale"].clone();
    assert_eq!(locale(home.path()), Value::Null);
    save_language(home.path(), "en");
    assert_eq!(locale(home.path()), "en");
    save_language(home.path(), "ja");
    assert_eq!(locale(home.path()), "ja");
}
