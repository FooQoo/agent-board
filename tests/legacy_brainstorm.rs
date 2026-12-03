//! Data written while brainstorm mode existed keeps working, and the mode itself is gone from the
//! CLI, the API, and the agent integration. Each test runs the real binary on a temporary data area.

mod common;

use common::{Running, demo_project, json_ok, run_cli};
use serde_json::json;

const QUESTION: &str = r#"{"questions":[{"body":"Who is the reader?","choices":[{"id":"a","label":"A"},{"id":"b","label":"B"}]}]}"#;

fn project_id(home: &std::path::Path) -> String {
    std::fs::read_dir(home.join("shared/projects"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .file_name()
        .into_string()
        .unwrap()
}

fn write_modes(home: &std::path::Path, entry: &str) {
    let dir = home.join(".internal");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("modes.json"),
        format!(r#"{{"projects":{{"{}":{entry}}}}}"#, project_id(home)),
    )
    .unwrap();
}

fn ask(home: &std::path::Path, extra: &[&str]) -> (i32, String, String) {
    let mut args = vec![
        "--project",
        "Demo",
        "--json",
        "message",
        "ask",
        "--actor",
        "ai",
        "--no-wait",
        "--kind",
        "decision",
        "--questions-json",
        QUESTION,
    ];
    args.extend(extra);
    run_cli(home, &args)
}

#[test]
fn brainstorm_is_no_longer_a_command_or_a_flag_or_a_skill() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let (code, _, _) = run_cli(
        home.path(),
        &["--project", "Demo", "mode", "brainstorm", "--target", "1"],
    );
    assert_ne!(code, 0);
    let (code, _, _) = run_cli(home.path(), &["--project", "Demo", "mode", "--target", "1"]);
    assert_ne!(code, 0);
    let (code, _, _) = ask(home.path(), &["--brainstorm"]);
    assert_ne!(code, 0);
    let (_, out, _) = run_cli(home.path(), &["skills", "brainstorm"]);
    assert!(out.contains("No topic named"), "{out}");
    let (code, out, _) = run_cli(home.path(), &["skills", "main"]);
    assert_eq!(code, 0);
    assert!(!out.to_lowercase().contains("brainstorm"));
    let shown = json_ok(home.path(), &["--project", "Demo", "mode", "--json"]);
    assert_eq!(shown["mode"]["kind"], "sparring");
}

#[test]
fn an_old_brainstorm_entry_follows_the_schedule_in_the_cli_and_the_progress_table() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let entry = |enabled: bool, start: &str, end: &str| {
        format!(
            r#"{{"kind":"brainstorm","since":"2026-11-24T12:00:00Z","target":{{"type":"epic","id":"WALL"}},"schedule":{{"enabled":{enabled},"start":"{start}","end":"{end}"}}}}"#
        )
    };
    // The binary runs with TZ=UTC: a window that covers now, then one that excludes it.
    let now = chrono::Utc::now();
    let minus = |m: i64| {
        (now - chrono::Duration::minutes(m))
            .format("%H:%M")
            .to_string()
    };
    let plus = |m: i64| {
        (now + chrono::Duration::minutes(m))
            .format("%H:%M")
            .to_string()
    };

    write_modes(home.path(), &entry(true, &minus(30), &plus(30)));
    let shown = json_ok(home.path(), &["--project", "Demo", "mode", "--json"]);
    assert_eq!(shown["mode"]["kind"], "sleep");
    assert_eq!(shown["mode"]["source"], "schedule");
    assert!(shown["mode"].get("target").is_none());
    let progress = json_ok(home.path(), &["--project", "Demo", "progress", "--json"]);
    assert_eq!(progress["mode"], "sleep");
    assert!(progress.get("modeTarget").is_none());

    write_modes(home.path(), &entry(true, &plus(60), &plus(120)));
    let shown = json_ok(home.path(), &["--project", "Demo", "mode", "--json"]);
    assert_eq!(shown["mode"]["kind"], "sparring");
    let progress = json_ok(home.path(), &["--project", "Demo", "progress", "--json"]);
    assert!(progress.get("mode").is_none());
    assert!(progress.get("modeTarget").is_none());

    // Saving a mode over the old entry drops the stale target.
    json_ok(
        home.path(),
        &["--project", "Demo", "mode", "sleep", "--json"],
    );
    let raw = std::fs::read_to_string(home.path().join(".internal/modes.json")).unwrap();
    assert!(
        !raw.contains("target") && !raw.contains("brainstorm"),
        "{raw}"
    );
    assert!(raw.contains("schedule"), "{raw}");
}

#[test]
fn the_api_refuses_brainstorm_and_reads_an_old_entry_as_sparring() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let id = project_id(home.path());
    write_modes(
        home.path(),
        r#"{"kind":"brainstorm","target":{"type":"task","id":"1"}}"#,
    );
    let server = Running::start(home.path());
    let got = server.get(&format!("/api/projects/{id}/mode")).json();
    assert_eq!(got["mode"], "sparring");
    assert!(got.get("target").is_none() && got.get("manual").is_none());
    for body in [
        json!({"mode": "brainstorm", "target": {"type": "task", "id": "1"}}),
        json!({"mode": "brainstorm"}),
    ] {
        let reply = server.write(
            "PUT",
            &format!("/api/projects/{id}/mode"),
            Some(&body.to_string()),
        );
        assert_eq!(reply.status, 422, "{}", reply.body);
        assert_eq!(reply.code(), "invalid_mode");
    }
    server.stop();
}

#[test]
fn a_question_saved_with_a_brainstorm_field_is_still_read_and_rewritten_without_it() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let (code, _, err) = ask(home.path(), &[]);
    assert_eq!(code, 0, "{err}");
    let file = find_question_file(&home.path().join("shared"));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("---\n"), "{text}");
    let old = text.replacen("---\n", "---\nbrainstorm:\n  type: epic\n  id: WALL\n", 1);
    std::fs::write(&file, old).unwrap();

    let messages = json_ok(
        home.path(),
        &["--project", "Demo", "message", "ls", "--json"],
    );
    assert!(messages.to_string().contains("Who is the reader?"));
    let (code, out, err) = run_cli(
        home.path(),
        &["--project", "Demo", "message", "show", "Q-1", "--json"],
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Who is the reader?"), "{out}");
    let server = Running::start(home.path());
    let id = project_id(home.path());
    let listed = server.get(&format!("/api/projects/{id}/messages"));
    assert_eq!(listed.status, 200, "{}", listed.body);
    assert!(listed.body.contains("Who is the reader?"));

    // An answer is saved without the stale field.
    let answered = json_ok(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "answer",
            "Q-1",
            "--actor",
            "human",
            "--via",
            "cli",
            "--choice",
            "other",
            "--text",
            "Me",
            "--json",
        ],
    );
    assert!(answered.to_string().contains("Me"), "{answered}");
    let raw = std::fs::read_to_string(&file).unwrap();
    assert!(!raw.contains("brainstorm"), "{raw}");
    server.stop();
}

fn find_question_file(dir: &std::path::Path) -> std::path::PathBuf {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            let found = std::panic::catch_unwind(|| find_question_file(&path));
            if let Ok(found) = found {
                return found;
            }
        } else if std::fs::read_to_string(&path)
            .map(|t| t.contains("Who is the reader?"))
            .unwrap_or(false)
        {
            return path;
        }
    }
    panic!("no question file under {}", dir.display());
}

#[test]
fn a_leftover_start_request_is_an_ordinary_request() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let (code, _, err) = run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "send",
            "--actor",
            "human",
            "--text",
            "Start brainstorming on task #1. Follow `agboard skills brainstorm`.",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let shown = json_ok(home.path(), &["--project", "Demo", "mode", "--json"]);
    assert_eq!(shown["mode"]["kind"], "sparring");
    let progress = json_ok(home.path(), &["--project", "Demo", "progress", "--json"]);
    assert!(progress.get("mode").is_none());
    // The ordinary flow still works next to it.
    assert_eq!(ask(home.path(), &[]).0, 0);
}
