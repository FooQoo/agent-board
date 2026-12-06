//! What the items and turns of a Codex thread look like in ACP: the updates the client logs,
//! and the tool calls of the approval requests it decides on.

use serde_json::{Value, json};

use crate::system::providers::acp_agent::translate::{Failure, TurnEnd};

/// The script a shell command runs: Codex reports `/bin/zsh -lc 'git status'`, the policy
/// wants `git status`. A command that is not a shell wrapper is returned as it is.
pub(super) fn script_of(command: &str) -> String {
    let command = command.trim();
    let mut words = command.splitn(3, ' ');
    let (shell, flag, rest) = (words.next(), words.next(), words.next());
    let is_shell = shell.is_some_and(|s| s.rsplit('/').next().is_some_and(|n| n.ends_with("sh")));
    match (is_shell, flag, rest) {
        (true, Some("-c" | "-lc" | "-ic"), Some(rest)) => unquote(rest.trim()),
        _ => command.to_owned(),
    }
}

fn unquote(text: &str) -> String {
    for quote in ['\'', '"'] {
        if let Some(inner) = text
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return inner.to_owned();
        }
    }
    text.to_owned()
}

/// The `tool_call` of a command item that starts. `command` is Codex's own text, kept as it
/// is: it is what the legacy log shows too.
pub(super) fn command_started(item: &Value) -> Value {
    let command = item["command"].as_str().unwrap_or("");
    json!({
        "sessionUpdate": "tool_call",
        "toolCallId": item["id"],
        "title": script_of(command),
        "kind": "execute",
        "status": "in_progress",
        "rawInput": {"command": command, "cwd": item["cwd"]},
    })
}

/// The `tool_call_update` of a command item that ended.
pub(super) fn command_completed(item: &Value) -> Value {
    let ok = item["status"] == "completed" && item["exitCode"].as_i64().is_none_or(|c| c == 0);
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": item["id"],
        "status": if ok { "completed" } else { "failed" },
        "rawOutput": {
            "output": item["aggregatedOutput"].as_str().unwrap_or(""),
            "exitCode": item["exitCode"],
        },
    })
}

/// The `toolCall` of an approval request for a command.
pub(super) fn command_ask(params: &Value) -> Value {
    let command = params["command"].as_str().unwrap_or("");
    let script = params["commandActions"]
        .as_array()
        .filter(|actions| actions.len() == 1)
        .and_then(|actions| actions[0]["command"].as_str())
        .map_or_else(|| script_of(command), str::to_owned);
    json!({
        "toolCallId": params["itemId"],
        "title": script,
        "kind": "execute",
        "status": "pending",
        // The shape the policy reads: the shell and the script it runs.
        "rawInput": {
            "command": ["bash", "-lc", script],
            "cwd": params["cwd"],
            "reason": params["reason"],
            "escalated": true,
        },
    })
}

/// The `toolCall` of an approval request for file changes. A request for a new writable root
/// (`grantRoot`) carries it, so the policy can refuse it.
pub(super) fn file_change_ask(params: &Value) -> Value {
    json!({
        "toolCallId": params["itemId"],
        "title": params["reason"].as_str().unwrap_or("Edit files"),
        "kind": "edit",
        "status": "pending",
        "rawInput": {"grantRoot": params["grantRoot"], "reason": params["reason"]},
    })
}

/// How a turn ended, from the `turn` of `turn/completed`. `reset` is the reset time of the
/// usage limit that Codex last reported, for a turn that failed on it.
pub(super) fn turn_end(turn: &Value, reset: Option<i64>) -> TurnEnd {
    match turn["status"].as_str() {
        Some("interrupted") => TurnEnd::Stopped("cancelled"),
        Some("failed") => {
            let error = &turn["error"];
            let mut failure = Failure::new(error["message"].as_str().unwrap_or("the turn failed"));
            if error["codexErrorInfo"] == "usageLimitExceeded" {
                failure.rate_limit = true;
                failure.resets_at = reset;
            }
            failure.auth_required |= error["codexErrorInfo"] == "unauthorized";
            TurnEnd::Failed(failure)
        }
        _ => TurnEnd::Stopped("end_turn"),
    }
}

/// The time the fullest usage window of an `account/rateLimits/updated` resets, in seconds.
pub(super) fn reset_of(params: &Value) -> Option<i64> {
    let limits = &params["rateLimits"];
    ["primary", "secondary"]
        .iter()
        .map(|window| &limits[window])
        .filter(|w| w["resetsAt"].as_i64().is_some_and(|t| t > 0))
        .max_by_key(|w| w["usedPercent"].as_i64().unwrap_or(0))
        .and_then(|w| w["resetsAt"].as_i64())
}
