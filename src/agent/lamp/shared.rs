//! The payload format that Claude Code introduced and Codex took over: the same
//! event and field names. Agents with this format start from [`read`] and handle
//! only what is their own.

use serde_json::Value;

use super::contract::{Reading, Signal};

pub(super) fn field<'a>(payload: &'a Value, key: &str) -> Option<&'a str> {
    payload.get(key)?.as_str().filter(|v| !v.is_empty())
}

/// A reading of `payload` with `signal`, for the chat the payload names.
pub(super) fn reading(payload: &Value, signal: Signal) -> Option<Reading> {
    Some(Reading {
        session: field(payload, "session_id")?.into(),
        folder: field(payload, "cwd").unwrap_or_default().into(),
        inside: field(payload, "agent_id").map(Into::into),
        signal,
    })
}

/// The events both have. `asks` names the tools that ask the person something.
pub(super) fn signal(payload: &Value, asks: &[&str]) -> Option<Signal> {
    let tool = field(payload, "tool_name");
    let asking = tool.is_some_and(|tool| asks.contains(&tool));
    let owned = |tool: Option<&str>| tool.map(str::to_owned);
    Some(match field(payload, "hook_event_name")? {
        "SessionStart" => Signal::Opened,
        "UserPromptSubmit" => Signal::Asked,
        "PostToolUse" => Signal::Thinking,
        "PreToolUse" | "PermissionRequest" if asking => Signal::NeedsReply,
        "PreToolUse" => Signal::UsesTool(owned(tool)?),
        "PermissionRequest" => Signal::NeedsPermission(owned(tool)),
        "Stop" => Signal::Finished,
        "Interrupt" => Signal::Interrupted,
        "SessionEnd" => Signal::Closed,
        // Helpers of the agent's own (such as prompt suggestions) have no type.
        "SubagentStart" => Signal::SubagentStarted {
            id: field(payload, "agent_id")?.into(),
            kind: field(payload, "agent_type")?.into(),
        },
        "SubagentStop" => Signal::SubagentStopped {
            id: field(payload, "agent_id")?.into(),
            kind: field(payload, "agent_type")?.into(),
        },
        _ => return None,
    })
}
