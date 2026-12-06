use serde_json::json;

use super::*;
use crate::system::run_log::{LogProvider, LogTail, Normalizer};

fn update(body: serde_json::Value) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s", "update": body}})
        .to_string()
}

fn chunk(text: &str) -> String {
    update(
        json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}),
    )
}

#[test]
fn a_tool_call_and_its_result_are_events() {
    let call = update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run cargo test",
        "kind": "execute", "status": "pending", "rawInput": {"command": ["cargo", "test"]},
    }));
    let event = &normalize_acp(&call)[0];
    assert_eq!(event.kind, LogKind::ToolCall);
    let tool = event.tool.as_ref().unwrap();
    assert_eq!((tool.id.as_str(), tool.name.as_str()), ("t1", "command"));
    assert_eq!(tool.input, "cargo test");

    let done = update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "failed",
        "rawOutput": {"output": "boom"},
    }));
    let result = normalize_acp(&done)[0].result.clone().unwrap();
    assert_eq!(result.tool_id, "t1");
    assert_eq!(result.output, "boom");
    assert!(result.is_error);

    // A progress update is not an event, and Claude's own tool name is kept.
    let progress = update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "in_progress",
    }));
    assert!(normalize_acp(&progress).is_empty());
    let named = update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "t2", "title": "Bash", "kind": "execute",
        "_meta": {"claudeCode": {"toolName": "Bash"}},
    }));
    assert_eq!(normalize_acp(&named)[0].tool.as_ref().unwrap().name, "Bash");
    // Every provider's meta key gives the same neutral event for the same tool.
    for key in TOOL_NAME_META_KEYS {
        let call = update(json!({
            "sessionUpdate": "tool_call", "toolCallId": "t3", "title": "Run", "kind": "execute",
            "rawInput": {"command": "cargo test"}, "_meta": {*key: {"toolName": "Bash"}},
        }));
        let event = &normalize_acp(&call)[0];
        let tool = event.tool.as_ref().unwrap();
        assert_eq!(
            (tool.name.as_str(), tool.input.as_str()),
            ("Bash", "cargo test"),
            "{key}"
        );
    }
}

#[test]
fn turns_start_with_our_prompt_and_end_with_its_reply() {
    let prompt = json!({"jsonrpc": "2.0", "id": 1, "method": "session/prompt", "params": {}});
    assert_eq!(
        normalize_acp(&prompt.to_string())[0].status,
        Some(LogStatus::TurnStarted)
    );
    let end = json!({"jsonrpc": "2.0", "id": 1, "result": {"stopReason": "end_turn"}});
    assert_eq!(
        normalize_acp(&end.to_string())[0].status,
        Some(LogStatus::TurnEnded)
    );
    let error = json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -1, "message": "no"}});
    let event = &normalize_acp(&error.to_string())[0];
    assert_eq!(
        (event.status, event.detail.as_deref()),
        (Some(LogStatus::Error), Some("no"))
    );
    // Replies that are not a turn's end, and lines that are not JSON, give nothing.
    assert!(normalize_acp(r#"{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s"}}"#).is_empty());
    assert!(normalize_acp("not json").is_empty());
}

#[test]
fn the_chunks_of_a_message_become_one_event_numbered_in_order() {
    let mut normalizer = Normalizer::for_provider(LogProvider::Acp);
    assert!(normalizer.push_line(&chunk("Hello, ")).is_empty());
    assert!(normalizer.push_line(&chunk("world.")).is_empty());
    let events =
        normalizer.push_line(r#"{"jsonrpc":"2.0","id":1,"result":{"stopReason":"end_turn"}}"#);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].text.as_deref(), Some("Hello, world."));
    assert_eq!((events[0].seq, events[1].seq), (0, 1));
    // A message still open when the log ends is handed over by `finish`.
    normalizer.push_line(&chunk("tail"));
    let last = normalizer.finish();
    assert_eq!(last[0].text.as_deref(), Some("tail"));
    assert_eq!(last[0].seq, 2);
}

#[test]
fn a_log_that_starts_with_the_marker_is_read_as_acp_whatever_the_provider() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("attempt-1.jsonl");
    let lines = [
        ACP_LOG_MARKER.to_owned(),
        r#"{"jsonrpc":"2.0","id":1,"method":"session/prompt","params":{}}"#.to_owned(),
        chunk("done"),
        r#"{"jsonrpc":"2.0","id":1,"result":{"stopReason":"end_turn"}}"#.to_owned(),
    ];
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    for provider in [LogProvider::Claude, LogProvider::Codex, LogProvider::Acp] {
        let events = LogTail::new(path.clone(), provider).poll().unwrap();
        let kinds: Vec<_> = events.iter().map(|e| (e.kind, e.status)).collect();
        assert_eq!(
            kinds,
            [
                (LogKind::Status, Some(LogStatus::TurnStarted)),
                (LogKind::AssistantText, None),
                (LogKind::Status, Some(LogStatus::TurnEnded)),
            ],
            "{provider:?}"
        );
    }
}

#[test]
fn a_notice_the_board_wrote_is_a_status_line() {
    let warning = r#"{"board":"notice","level":"warning","text":"careful"}"#;
    let events = normalize_acp(warning);
    assert_eq!(events[0].kind, LogKind::Status);
    assert_eq!(events[0].status, Some(LogStatus::Warning));
    assert_eq!(events[0].detail.as_deref(), Some("careful"));
    let error = normalize_acp(r#"{"board":"notice","level":"error","text":"sign in"}"#);
    assert_eq!(error[0].status, Some(LogStatus::Error));
    assert!(normalize_acp(r#"{"board":"notice","level":"error"}"#).is_empty());
    // How the session started, such as which permission rules decide, is a start line.
    let info = normalize_acp(r#"{"board":"notice","level":"info","text":"Permissions: x"}"#);
    assert_eq!(info[0].status, Some(LogStatus::Started));
    assert_eq!(info[0].detail.as_deref(), Some("Permissions: x"));
}
