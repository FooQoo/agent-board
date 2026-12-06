//! Turns the Codex output of an attempt into [`LogEvent`]s. Two dialects share the file
//! format: the app-server's JSON-RPC notifications (`item/completed`) and `codex exec --json`
//! events (`item.completed`). Item type names differ only in case and separators.

use serde_json::Value;

use super::event::{
    INPUT_LIMIT, LogEvent, LogKind, LogStatus, OUTPUT_LIMIT, ToolCall, ToolOutput, cut,
};

/// The events of one line of the file. `seq` is left 0; use `Normalizer` to number them.
/// Replies, acks, noise, and unknown lines give no events.
pub fn normalize_codex(line: &str) -> Vec<LogEvent> {
    let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
        return Vec::new();
    };
    let name = value
        .get("method")
        .or_else(|| value.get("type"))
        .and_then(Value::as_str);
    let Some(name) = name else {
        return Vec::new();
    };
    let params = value.get("params").unwrap_or(&value);
    match name.replace('.', "/").as_str() {
        "turn/started" => status(LogStatus::TurnStarted, None),
        "turn/completed" => turn_completed(params),
        "turn/failed" | "error" => status(LogStatus::Error, error_message(params)),
        "item/started" => params.get("item").map_or_else(Vec::new, started),
        "item/completed" => params.get("item").map_or_else(Vec::new, completed),
        _ => Vec::new(),
    }
}

fn status(state: LogStatus, detail: Option<String>) -> Vec<LogEvent> {
    let mut event = LogEvent::new(LogKind::Status, None);
    event.status = Some(state);
    event.detail = detail;
    vec![event]
}

fn error_message(params: &Value) -> Option<String> {
    let error = params.get("error").unwrap_or(params);
    error
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| error.as_str())
        .map(str::to_owned)
}

fn turn_completed(params: &Value) -> Vec<LogEvent> {
    let turn = params.get("turn").unwrap_or(params);
    if turn.get("status").and_then(Value::as_str) == Some("failed") {
        return status(LogStatus::Error, error_message(turn));
    }
    status(LogStatus::TurnEnded, None)
}

/// The item type without case or separators: `commandExecution` and `command_execution` match.
fn item_type(item: &Value) -> String {
    item.get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .replace(['_', '-'], "")
        .to_lowercase()
}

fn started(item: &Value) -> Vec<LogEvent> {
    let Some(id) = item.get("id").and_then(Value::as_str) else {
        return Vec::new();
    };
    let (name, input) = match item_type(item).as_str() {
        "commandexecution" => (
            "command".to_owned(),
            item.get("command")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        ),
        "mcptoolcall" => {
            let tool = item.get("tool").and_then(Value::as_str).unwrap_or("tool");
            let name = match item.get("server").and_then(Value::as_str) {
                Some(server) => format!("{server}/{tool}"),
                None => tool.to_owned(),
            };
            let input = item
                .get("arguments")
                .filter(|a| !a.is_null())
                .map(Value::to_string)
                .unwrap_or_default();
            (name, input)
        }
        _ => return Vec::new(),
    };
    let (kept, truncated) = cut(&input, INPUT_LIMIT);
    let mut event = LogEvent::new(LogKind::ToolCall, None);
    event.tool = Some(ToolCall {
        id: id.to_owned(),
        name,
        input: kept.to_owned(),
        input_truncated: truncated,
        subagent: false,
        card_id: None,
    });
    vec![event]
}

fn completed(item: &Value) -> Vec<LogEvent> {
    let kind = item_type(item);
    if kind == "agentmessage" {
        let text = item.get("text").and_then(Value::as_str).unwrap_or("");
        if text.trim().is_empty() {
            return Vec::new();
        }
        let mut event = LogEvent::new(LogKind::AssistantText, None);
        event.text = Some(text.to_owned());
        return vec![event];
    }
    let Some(id) = item.get("id").and_then(Value::as_str) else {
        return Vec::new();
    };
    let (full, is_error) = match kind.as_str() {
        "commandexecution" => {
            let out = ["aggregatedOutput", "aggregated_output"]
                .iter()
                .find_map(|k| item.get(k).and_then(Value::as_str))
                .unwrap_or("");
            let code = ["exitCode", "exit_code"]
                .iter()
                .find_map(|k| item.get(k).and_then(Value::as_i64));
            let failed = item.get("status").and_then(Value::as_str) == Some("failed");
            (out.to_owned(), failed || code.is_some_and(|c| c != 0))
        }
        "mcptoolcall" => {
            let error = item.get("error").filter(|e| !e.is_null());
            let body = error.or_else(|| item.get("result").filter(|r| !r.is_null()));
            (body.map(mcp_text).unwrap_or_default(), error.is_some())
        }
        _ => return Vec::new(),
    };
    let (kept, truncated) = cut(&full, OUTPUT_LIMIT);
    let mut event = LogEvent::new(LogKind::ToolResult, None);
    event.result = Some(ToolOutput {
        tool_id: id.to_owned(),
        output: kept.to_owned(),
        truncated,
        total_bytes: full.len(),
        is_error,
    });
    vec![event]
}

/// The text blocks of an MCP result or the message of its error; else the JSON.
fn mcp_text(body: &Value) -> String {
    if let Some(message) = body.get("message").and_then(Value::as_str) {
        return message.to_owned();
    }
    match body.get("content").and_then(Value::as_array) {
        Some(items) => items
            .iter()
            .filter_map(|item| item.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        None => body.to_string(),
    }
}

#[cfg(test)]
mod tests;
