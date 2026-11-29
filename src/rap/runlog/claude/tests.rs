use super::*;
use crate::rap::runlog::{INPUT_LIMIT, Normalizer, OUTPUT_LIMIT};

const SESSION: &str = include_str!("../../../../tests/fixtures/runlog/claude-session.jsonl");
const FAILED: &str = include_str!("../../../../tests/fixtures/runlog/claude-failed.jsonl");

fn run(file: &str) -> Vec<LogEvent> {
    let mut normalizer = Normalizer::new();
    file.lines()
        .flat_map(|line| normalizer.push_line(line))
        .collect()
}

#[test]
fn a_session_maps_every_kind_and_drops_noise() {
    let events = run(SESSION);
    let kinds: Vec<_> = events.iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        [
            LogKind::Status,
            LogKind::AssistantText,
            LogKind::ToolCall,
            LogKind::ToolResult,
            LogKind::ToolCall,
            LogKind::ToolResult,
            LogKind::AssistantText,
            LogKind::Status,
        ]
    );
    assert_eq!(events[0].status, Some(LogStatus::Started));
    assert_eq!(events[1].text.as_deref(), Some("I will list the files."));
    assert_eq!(events[1].ts.as_deref(), Some("2026-11-29T17:54:51.000Z"));
    let call = events[2].tool.as_ref().unwrap();
    assert_eq!((call.id.as_str(), call.name.as_str()), ("toolu_01", "Bash"));
    assert_eq!(call.input, "ls -la");
    assert!(!call.input_truncated);
    assert_eq!(
        events[4].tool.as_ref().unwrap().input,
        "/work/project/a.txt"
    );
    let ok = events[3].result.as_ref().unwrap();
    assert_eq!(
        (ok.tool_id.as_str(), ok.output.as_str()),
        ("toolu_01", "a.txt\nb.txt")
    );
    assert!(!ok.is_error && !ok.truncated);
    let bad = events[5].result.as_ref().unwrap();
    assert_eq!(bad.output, "file not found");
    assert!(bad.is_error);
    assert_eq!(events[7].status, Some(LogStatus::Ended));
    assert_eq!(events[7].detail.as_deref(), Some("completed"));
}

#[test]
fn a_failed_run_gives_a_user_note_and_an_error_status() {
    let events = run(FAILED);
    assert_eq!(events[1].kind, LogKind::UserNote);
    assert_eq!(events[1].text.as_deref(), Some("Please continue."));
    assert_eq!(events[2].status, Some(LogStatus::Error));
    assert_eq!(events[2].detail.as_deref(), Some("aborted"));
}

#[test]
fn seq_is_deterministic_whatever_the_chunking() {
    let events = run(SESSION);
    assert_eq!(
        events.iter().map(|e| e.seq).collect::<Vec<_>>(),
        (0..events.len() as u64).collect::<Vec<_>>()
    );
    let lines: Vec<&str> = SESSION.lines().collect();
    let mut normalizer = Normalizer::new();
    let mut again = Vec::new();
    for chunk in lines.chunks(3) {
        for line in chunk {
            again.extend(normalizer.push_line(line));
        }
    }
    assert_eq!(events, again);
}

#[test]
fn long_input_and_output_are_cut_on_a_character_boundary() {
    let command = "é".repeat(INPUT_LIMIT);
    let line = serde_json::json!({"type":"assistant","message":{"content":[
        {"type":"tool_use","id":"t","name":"Bash","input":{"command":command}}]}});
    let call = normalize_claude(&line.to_string())[0].tool.clone().unwrap();
    assert!(call.input_truncated);
    assert!(call.input.len() <= INPUT_LIMIT);

    let output = "x".repeat(OUTPUT_LIMIT + 100);
    let line = serde_json::json!({"type":"user","message":{"content":[
        {"type":"tool_result","tool_use_id":"t","content":output}]}});
    let result = normalize_claude(&line.to_string())[0]
        .result
        .clone()
        .unwrap();
    assert!(result.truncated);
    assert_eq!(result.output.len(), OUTPUT_LIMIT);
    assert_eq!(result.total_bytes, OUTPUT_LIMIT + 100);
}

#[test]
fn malformed_and_unknown_lines_give_nothing() {
    let mut normalizer = Normalizer::new();
    for line in [
        "",
        "not json",
        r#"{"type":"assistant","message":{"content":[{"type":"text""#,
        r#"{"type":"assistant"}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"tool_use"}]}}"#,
        r#"{"type":"user","message":{"content":[{"type":"tool_result"}]}}"#,
        r#"{"type":"mystery"}"#,
        "[1,2]",
    ] {
        assert!(normalizer.push_line(line).is_empty(), "{line}");
    }
    assert_eq!(normalizer.push_line(r#"{"type":"result"}"#)[0].seq, 0);
}

#[test]
fn json_uses_camel_case_and_only_the_fields_of_the_kind() {
    let events = run(SESSION);
    let call = serde_json::to_value(&events[2]).unwrap();
    assert_eq!(call["kind"], "tool_call");
    assert_eq!(call["tool"]["inputTruncated"], false);
    assert!(call.get("result").is_none() && call.get("text").is_none());
    let result = serde_json::to_value(&events[3]).unwrap();
    assert_eq!(result["result"]["toolId"], "toolu_01");
    assert_eq!(result["result"]["totalBytes"], 11);
    assert_eq!(result["result"]["isError"], false);
}
