use super::*;
use crate::runtime::runlog::{LogProvider, Normalizer};

const SESSION: &str = include_str!("../../../../tests/fixtures/runlog/codex-session.jsonl");
const FAILED: &str = include_str!("../../../../tests/fixtures/runlog/codex-failed.jsonl");
const EXEC: &str = include_str!("../../../../tests/fixtures/runlog/codex-exec.jsonl");
const CLAUDE: &str = include_str!("../../../../tests/fixtures/runlog/claude-session.jsonl");

fn run(provider: LogProvider, file: &str) -> Vec<LogEvent> {
    let mut normalizer = Normalizer::for_provider(provider);
    file.lines()
        .flat_map(|line| normalizer.push_line(line))
        .collect()
}

fn kinds(events: &[LogEvent]) -> Vec<LogKind> {
    events.iter().map(|e| e.kind).collect()
}

#[test]
fn a_session_maps_every_kind_and_drops_noise() {
    let events = run(LogProvider::Codex, SESSION);
    assert_eq!(events.len(), 8);
    assert_eq!(events[0].status, Some(LogStatus::TurnStarted));
    assert_eq!(events[1].text.as_deref(), Some("I will list the files."));
    let call = events[2].tool.as_ref().unwrap();
    assert_eq!((call.id.as_str(), call.input.as_str()), ("i2", "ls -la"));
    let ok = events[3].result.as_ref().unwrap();
    assert_eq!(
        (ok.tool_id.as_str(), ok.output.as_str()),
        ("i2", "a.txt\nb.txt")
    );
    assert!(!ok.is_error);
    let mcp = events[4].tool.as_ref().unwrap();
    assert_eq!(mcp.name, "docs/read");
    assert_eq!(mcp.input, r#"{"path":"/work/project/a.txt"}"#);
    let bad = events[5].result.as_ref().unwrap();
    assert_eq!(bad.output, "file not found");
    assert!(bad.is_error);
    assert_eq!(events[6].text.as_deref(), Some("Done."));
    assert_eq!(events[7].status, Some(LogStatus::TurnEnded));
    assert_eq!(
        events.iter().map(|e| e.seq).collect::<Vec<_>>(),
        (0..8).collect::<Vec<_>>()
    );
}

#[test]
fn a_failed_turn_gives_error_statuses() {
    let events = run(LogProvider::Codex, FAILED);
    assert_eq!(events[0].status, Some(LogStatus::TurnStarted));
    assert_eq!(events[1].status, Some(LogStatus::Error));
    assert_eq!(events[1].detail.as_deref(), Some("stream disconnected"));
    assert_eq!(events[2].status, Some(LogStatus::Error));
}

#[test]
fn the_exec_dialect_is_read_too() {
    let events = run(LogProvider::Codex, EXEC);
    assert_eq!(events.len(), 8);
    assert_eq!(events[3].result.as_ref().unwrap().output, "a.txt\nb.txt");
    assert_eq!(events[5].result.as_ref().unwrap().output, "hello");
    assert!(!events[5].result.as_ref().unwrap().is_error);
}

#[test]
fn a_failing_command_is_an_error_result() {
    let line = r#"{"method":"item/completed","params":{"item":{"type":"commandExecution","id":"c","aggregatedOutput":"boom","exitCode":2}}}"#;
    let events = normalize_codex(line);
    assert!(events[0].result.as_ref().unwrap().is_error);
}

#[test]
fn unknown_and_malformed_lines_give_nothing() {
    for line in [
        "",
        "not json",
        "[1,2]",
        r#"{"method":"some/new/thing","params":{"x":1}}"#,
        r#"{"method":"item/started","params":{}}"#,
        r#"{"method":"item/started","params":{"item":{"type":"commandExecution"}}}"#,
        r#"{"method":"item/completed","params":{"item":{"type":"futureThing","id":"z"}}}"#,
        r#"{"id":9,"result":{}}"#,
        r#"{"id":9,"error":{"code":1,"message":"no"}}"#,
    ] {
        assert!(normalize_codex(line).is_empty(), "{line}");
    }
}

#[test]
fn long_input_and_output_are_cut() {
    let long = "x".repeat(10_000);
    let start = format!(
        r#"{{"method":"item/started","params":{{"item":{{"type":"commandExecution","id":"c","command":"{long}"}}}}}}"#
    );
    let call = normalize_codex(&start).remove(0).tool.unwrap();
    assert_eq!(call.input.len(), crate::runtime::runlog::INPUT_LIMIT);
    assert!(call.input_truncated);
    let done = format!(
        r#"{{"method":"item/completed","params":{{"item":{{"type":"commandExecution","id":"c","aggregatedOutput":"{long}","exitCode":0}}}}}}"#
    );
    let out = normalize_codex(&done).remove(0).result.unwrap();
    assert_eq!(out.output.len(), crate::runtime::runlog::OUTPUT_LIMIT);
    assert!(out.truncated);
    assert_eq!(out.total_bytes, 10_000);
}

#[test]
fn the_same_story_gives_the_same_kinds_in_both_providers() {
    let claude = kinds(&run(LogProvider::Claude, CLAUDE));
    for file in [SESSION, EXEC] {
        assert_eq!(kinds(&run(LogProvider::Codex, file)), claude);
    }
}
