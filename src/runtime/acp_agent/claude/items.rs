//! What the messages of Claude Code's stream-json look like in ACP.

use serde_json::{Value, json};

/// The ACP kind of a Claude Code tool.
pub(super) fn kind_of(tool: &str) -> &'static str {
    match tool {
        "Bash" => "execute",
        "Read" => "read",
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => "edit",
        "Glob" | "Grep" | "LS" => "search",
        "WebFetch" | "WebSearch" => "fetch",
        _ => "other",
    }
}

/// The one-line title of a tool call: the command, the file, or the pattern.
fn title_of(tool: &str, input: &Value) -> String {
    [
        "command",
        "file_path",
        "notebook_path",
        "pattern",
        "url",
        "query",
    ]
    .iter()
    .find_map(|key| input[key].as_str())
    .map_or_else(|| tool.to_owned(), str::to_owned)
}

/// The `tool_call` of a `tool_use` block, and the `toolCall` of a permission request for one.
pub(super) fn tool_call(id: &Value, tool: &str, input: &Value, status: &str) -> Value {
    json!({
        "toolCallId": id,
        "title": title_of(tool, input),
        "kind": kind_of(tool),
        "status": status,
        "rawInput": input,
        "_meta": {"claudeCode": {"toolName": tool}},
    })
}

/// The text of a `tool_result` block's content: a string, or a list of text blocks.
fn result_text(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|b| b["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// The updates of one `assistant` or `user` message: text, and the start or end of tools.
pub(super) fn message_updates(line: &Value) -> Vec<Value> {
    let blocks = line["message"]["content"].as_array().into_iter().flatten();
    let mut updates = Vec::new();
    for block in blocks {
        match (line["type"].as_str(), block["type"].as_str()) {
            (Some("assistant"), Some("text")) => {
                let text = block["text"].as_str().unwrap_or("");
                if !text.is_empty() {
                    let content = json!({"type": "text", "text": text});
                    updates
                        .push(json!({"sessionUpdate": "agent_message_chunk", "content": content}));
                }
            }
            (Some("assistant"), Some("tool_use")) => {
                let tool = block["name"].as_str().unwrap_or("tool");
                let mut call = tool_call(&block["id"], tool, &block["input"], "in_progress");
                call["sessionUpdate"] = json!("tool_call");
                updates.push(call);
            }
            (Some("user"), Some("tool_result")) => {
                let failed = block["is_error"].as_bool().unwrap_or(false);
                updates.push(json!({
                    "sessionUpdate": "tool_call_update",
                    "toolCallId": block["tool_use_id"],
                    "status": if failed { "failed" } else { "completed" },
                    "rawOutput": result_text(&block["content"]),
                }));
            }
            _ => {}
        }
    }
    updates
}

/// The `control_response` that answers the permission request `request_id`.
pub(super) fn permission_answer(request_id: &str, input: &Value, allow: bool) -> String {
    let body = if allow {
        json!({"behavior": "allow", "updatedInput": input})
    } else {
        json!({"behavior": "deny", "message": "The board's policy does not allow this tool."})
    };
    json!({
        "type": "control_response",
        "response": {"subtype": "success", "request_id": request_id, "response": body},
    })
    .to_string()
}

/// A `control_request` of ours.
pub(super) fn control(request_id: &str, request: Value) -> String {
    json!({"type": "control_request", "request_id": request_id, "request": request}).to_string()
}

/// The `user` line that sends `text` to the session.
pub(super) fn user_line(text: &str) -> String {
    json!({"type": "user", "message": {"role": "user", "content": text}}).to_string()
}
