//! Turns the raw JSON-RPC log of an ACP session into [`LogEvent`]s. The log holds both
//! directions: `session/update` notifications from the adapter, and the requests and replies
//! of the turns. The agent's text arrives in small chunks; `chunk_text` picks one out so the
//! normalizer can join the chunks of a message into one event.

use serde_json::Value;

mod meta;

pub use meta::{TOOL_NAME_META_KEYS, tool_name_in_meta};

use super::event::{
    INPUT_LIMIT, LogEvent, LogKind, LogStatus, OUTPUT_LIMIT, ToolCall, ToolOutput, cut,
};

/// The first line of an attempt log written by the ACP client. A reader that finds it first
/// reads the rest of the file as ACP, whatever provider the attempt is for.
pub const ACP_LOG_MARKER: &str = r#"{"board":"acp-log","version":1}"#;

/// Whether `line` is the marker of an ACP attempt log.
pub fn is_acp_marker(line: &str) -> bool {
    line.trim() == ACP_LOG_MARKER
}

/// The text of an `agent_message_chunk` update; `None` for every other line.
pub(super) fn chunk_text(line: &str) -> Option<String> {
    if !line.contains("agent_message_chunk") {
        return None;
    }
    let value: Value = serde_json::from_str(line.trim()).ok()?;
    let update = value.pointer("/params/update")?;
    if update.get("sessionUpdate")?.as_str()? != "agent_message_chunk" {
        return None;
    }
    update.pointer("/content/text")?.as_str().map(str::to_owned)
}

/// The event of joined agent text.
pub(super) fn text_event(text: &str) -> Option<LogEvent> {
    if text.trim().is_empty() {
        return None;
    }
    let mut event = LogEvent::new(LogKind::AssistantText, None);
    event.text = Some(text.to_owned());
    Some(event)
}

/// The events of one line of the log, except the agent's text chunks. `seq` is left 0; use
/// `Normalizer` to number them. Anything not understood gives no events.
pub fn normalize_acp(line: &str) -> Vec<LogEvent> {
    let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
        return Vec::new();
    };
    if value.get("board").and_then(Value::as_str) == Some("notice") {
        return notice(&value);
    }
    match value.get("method").and_then(Value::as_str) {
        Some("session/update") => update(value.pointer("/params/update")),
        // Our own prompt starts a turn.
        Some("session/prompt") => status(LogStatus::TurnStarted, None),
        Some(_) => Vec::new(),
        None => reply(&value),
    }
}

/// A line the board itself wrote into the log (see `execution::acp::notice`): how the session
/// started (`info`, such as which permission rules decide), a warning, or the reason the
/// client ended the session.
fn notice(value: &Value) -> Vec<LogEvent> {
    let state = match value.get("level").and_then(Value::as_str) {
        Some("info") => LogStatus::Started,
        Some("error") => LogStatus::Error,
        _ => LogStatus::Warning,
    };
    match value.get("text").and_then(Value::as_str) {
        Some(text) => status(state, Some(text.to_owned())),
        None => Vec::new(),
    }
}

fn status(state: LogStatus, detail: Option<String>) -> Vec<LogEvent> {
    let mut event = LogEvent::new(LogKind::Status, None);
    event.status = Some(state);
    event.detail = detail;
    vec![event]
}

/// A reply: the end of a prompt turn (`stopReason`), or an error.
fn reply(value: &Value) -> Vec<LogEvent> {
    if value.pointer("/result/stopReason").is_some() {
        return status(LogStatus::TurnEnded, None);
    }
    match value.pointer("/error/message").and_then(Value::as_str) {
        Some(message) => status(LogStatus::Error, Some(message.to_owned())),
        None => Vec::new(),
    }
}

fn update(update: Option<&Value>) -> Vec<LogEvent> {
    let Some(update) = update else {
        return Vec::new();
    };
    match update.get("sessionUpdate").and_then(Value::as_str) {
        Some("tool_call") => tool_call(update),
        Some("tool_call_update") => tool_result(update),
        _ => Vec::new(),
    }
}

/// The name of a tool: the agent's own (see `meta`), else by kind.
fn tool_name(update: &Value) -> String {
    if let Some(name) = update
        .get("_meta")
        .and_then(Value::as_object)
        .and_then(tool_name_in_meta)
    {
        return name;
    }
    match update.get("kind").and_then(Value::as_str) {
        Some("execute") => "command".to_owned(),
        Some(kind @ ("read" | "edit" | "delete" | "move" | "search" | "fetch")) => kind.to_owned(),
        _ => update
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("tool")
            .to_owned(),
    }
}

/// The command, path, or other main argument of a tool call; else its JSON, else the title.
fn summary(update: &Value) -> String {
    let title = update.get("title").and_then(Value::as_str).unwrap_or("");
    let Some(input) = update.get("rawInput").filter(|v| !v.is_null()) else {
        return title.to_owned();
    };
    for key in ["command", "file_path", "path", "pattern", "url", "query"] {
        match input.get(key) {
            Some(Value::String(text)) => return text.clone(),
            Some(Value::Array(parts)) => {
                let words: Vec<&str> = parts.iter().filter_map(Value::as_str).collect();
                return words.join(" ");
            }
            _ => {}
        }
    }
    input.to_string()
}

fn tool_call(update: &Value) -> Vec<LogEvent> {
    let Some(id) = update.get("toolCallId").and_then(Value::as_str) else {
        return Vec::new();
    };
    let input = summary(update);
    let (kept, truncated) = cut(&input, INPUT_LIMIT);
    let mut event = LogEvent::new(LogKind::ToolCall, None);
    event.tool = Some(ToolCall {
        id: id.to_owned(),
        name: tool_name(update),
        input: kept.to_owned(),
        input_truncated: truncated,
        subagent: false,
        card_id: None,
    });
    vec![event]
}

/// The text of a finished tool call: its raw output, else its text content.
fn output_text(update: &Value) -> String {
    match update.get("rawOutput").filter(|v| !v.is_null()) {
        Some(Value::String(text)) => return text.clone(),
        Some(other) => {
            for key in ["output", "stdout", "text"] {
                if let Some(text) = other.get(key).and_then(Value::as_str) {
                    return text.to_owned();
                }
            }
            return other.to_string();
        }
        None => {}
    }
    update
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|block| block.pointer("/content/text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n")
}

fn tool_result(update: &Value) -> Vec<LogEvent> {
    let failed = match update.get("status").and_then(Value::as_str) {
        Some("completed") => false,
        Some("failed") => true,
        _ => return Vec::new(),
    };
    let Some(id) = update.get("toolCallId").and_then(Value::as_str) else {
        return Vec::new();
    };
    let full = output_text(update);
    let (kept, truncated) = cut(&full, OUTPUT_LIMIT);
    let mut event = LogEvent::new(LogKind::ToolResult, None);
    event.result = Some(ToolOutput {
        tool_id: id.to_owned(),
        output: kept.to_owned(),
        truncated,
        total_bytes: full.len(),
        is_error: failed,
    });
    vec![event]
}

#[cfg(test)]
mod tests;
