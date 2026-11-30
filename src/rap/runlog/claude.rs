//! Turns the Claude Code stream-json output of an attempt into [`LogEvent`]s.

use serde_json::Value;

use super::event::{
    INPUT_LIMIT, LogEvent, LogKind, LogStatus, OUTPUT_LIMIT, ToolCall, ToolOutput, cut,
};

/// The events of one line of the file. `seq` is left 0; use [`Normalizer`] to number them.
/// A malformed or unknown line gives no events.
pub fn normalize_claude(line: &str) -> Vec<LogEvent> {
    let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
        return Vec::new();
    };
    let ts = value.get("timestamp").and_then(Value::as_str);
    let mut events = match value.get("type").and_then(Value::as_str) {
        Some("assistant") => assistant(&value, ts),
        Some("user") => user(&value, ts),
        Some("system") => system(&value),
        Some("result") => result(&value),
        _ => Vec::new(),
    };
    // What a subagent says and does names the call that started it.
    if let Some(parent) = value.get("parent_tool_use_id").and_then(Value::as_str) {
        events.retain(|event| event.kind != LogKind::UserNote);
        for event in &mut events {
            event.parent_tool_id = Some(parent.to_owned());
        }
    }
    events
}

fn blocks(value: &Value) -> impl Iterator<Item = &Value> {
    value
        .pointer("/message/content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn text_event(kind: LogKind, ts: Option<&str>, text: &str) -> Option<LogEvent> {
    if text.trim().is_empty() {
        return None;
    }
    let mut event = LogEvent::new(kind, ts);
    event.text = Some(text.to_owned());
    Some(event)
}

fn assistant(value: &Value, ts: Option<&str>) -> Vec<LogEvent> {
    let mut events = Vec::new();
    for block in blocks(value) {
        match block.get("type").and_then(Value::as_str) {
            Some("text") => {
                let text = block.get("text").and_then(Value::as_str).unwrap_or("");
                events.extend(text_event(LogKind::AssistantText, ts, text));
            }
            Some("tool_use") => {
                let (Some(id), Some(name)) = (
                    block.get("id").and_then(Value::as_str),
                    block.get("name").and_then(Value::as_str),
                ) else {
                    continue;
                };
                let (input, input_truncated) = summarize(block.get("input"));
                // The subagent tool is `Agent` (`Task` in earlier versions of Claude Code).
                let subagent = matches!(name, "Agent" | "Task");
                let card_id = subagent.then(|| card_of(&input)).flatten();
                let mut event = LogEvent::new(LogKind::ToolCall, ts);
                event.tool = Some(ToolCall {
                    id: id.to_owned(),
                    name: name.to_owned(),
                    input,
                    input_truncated,
                    subagent,
                    card_id,
                });
                events.push(event);
            }
            _ => {}
        }
    }
    events
}

/// The card a subagent was started for: its description begins with `Card #<id>`.
fn card_of(description: &str) -> Option<i64> {
    let digits: String = description
        .trim_start()
        .strip_prefix("Card #")?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The command, path, or other main argument of a tool call; else its JSON.
fn summarize(input: Option<&Value>) -> (String, bool) {
    const KEYS: [&str; 7] = [
        "command",
        "file_path",
        "path",
        "pattern",
        "url",
        "query",
        "description",
    ];
    let Some(input) = input else {
        return (String::new(), false);
    };
    let text = KEYS
        .iter()
        .find_map(|key| input.get(key).and_then(Value::as_str))
        .map_or_else(|| input.to_string(), str::to_owned);
    let (kept, truncated) = cut(&text, INPUT_LIMIT);
    (kept.to_owned(), truncated)
}

fn user(value: &Value, ts: Option<&str>) -> Vec<LogEvent> {
    if let Some(text) = value.pointer("/message/content").and_then(Value::as_str) {
        return text_event(LogKind::UserNote, ts, text)
            .into_iter()
            .collect();
    }
    let mut events = Vec::new();
    for block in blocks(value) {
        match block.get("type").and_then(Value::as_str) {
            Some("tool_result") => {
                let Some(tool_id) = block.get("tool_use_id").and_then(Value::as_str) else {
                    continue;
                };
                let full = result_text(block.get("content"));
                let (kept, truncated) = cut(&full, OUTPUT_LIMIT);
                let mut event = LogEvent::new(LogKind::ToolResult, ts);
                event.result = Some(ToolOutput {
                    tool_id: tool_id.to_owned(),
                    output: kept.to_owned(),
                    truncated,
                    total_bytes: full.len(),
                    is_error: block.get("is_error").and_then(Value::as_bool) == Some(true),
                });
                events.push(event);
            }
            Some("text") => {
                let text = block.get("text").and_then(Value::as_str).unwrap_or("");
                events.extend(text_event(LogKind::UserNote, ts, text));
            }
            _ => {}
        }
    }
    events
}

/// A tool result is a string or a list of blocks; only text is kept.
fn result_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn status(status: LogStatus, detail: Option<String>) -> Vec<LogEvent> {
    let mut event = LogEvent::new(LogKind::Status, None);
    event.status = Some(status);
    event.detail = detail;
    vec![event]
}

/// Only `init` carries meaning; hooks, token counts, and task notices are noise.
fn system(value: &Value) -> Vec<LogEvent> {
    match value.get("subtype").and_then(Value::as_str) {
        Some("init") => status(LogStatus::Started, None),
        _ => Vec::new(),
    }
}

fn result(value: &Value) -> Vec<LogEvent> {
    let failed = value.get("is_error").and_then(Value::as_bool) == Some(true);
    let detail = ["terminal_reason", "subtype"]
        .iter()
        .find_map(|key| value.get(key).and_then(Value::as_str))
        .map(str::to_owned);
    let state = if failed {
        LogStatus::Error
    } else {
        LogStatus::Ended
    };
    status(state, detail)
}

#[cfg(test)]
mod tests;
