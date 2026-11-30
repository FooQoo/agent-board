//! The reply to one `session/request_permission`: the policy's verdict, as the option of the
//! kind the adapter offered, and a denied tool recorded on the run.

use agent_client_protocol::v1::schema::{
    PermissionOptionKind, RequestPermissionOutcome, RequestPermissionRequest,
    RequestPermissionResponse, SelectedPermissionOutcome,
};
use serde_json::Value;

use super::policy::{Kind, Verdict, decide};
use crate::rap::SessionPhase;
use crate::rap::scheduler::output::Observed;

/// The agent's own name for the tool (see `runlog::tool_name_in_meta`), when it gives one.
fn tool_name(meta: Option<&serde_json::Map<String, Value>>) -> Option<String> {
    crate::rap::runlog::tool_name_in_meta(meta?)
}

/// Answer `request` for a session in `phase`. The adapter's options are chosen by kind, never
/// by position or name; a request with no option of the wanted kind is cancelled.
pub(super) fn answer(
    phase: SessionPhase,
    observed: &Observed,
    request: &RequestPermissionRequest,
) -> RequestPermissionResponse {
    let fields = &request.tool_call.fields;
    let kind = serde_json::to_value(fields.kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned));
    let name = tool_name(request.tool_call.meta.as_ref());
    let verdict = decide(
        phase,
        Kind::of(kind.as_deref(), name.as_deref()),
        fields.raw_input.as_ref(),
        fields.title.as_deref(),
        name.as_deref(),
    );
    let wanted: &[PermissionOptionKind] = match &verdict {
        Verdict::Allow => &[
            PermissionOptionKind::AllowOnce,
            PermissionOptionKind::AllowAlways,
        ],
        Verdict::Deny(_) => &[
            PermissionOptionKind::RejectOnce,
            PermissionOptionKind::RejectAlways,
        ],
    };
    if let Verdict::Deny(name) = &verdict {
        let mut tools = observed
            .denied_tools
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if !tools.contains(name) {
            tools.push(name.clone());
        }
    }
    let chosen = wanted.iter().find_map(|kind| {
        request
            .options
            .iter()
            .find(|option| option.kind == *kind)
            .map(|option| option.option_id.clone())
    });
    let outcome = chosen.map_or(RequestPermissionOutcome::Cancelled, |id| {
        RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(id))
    });
    RequestPermissionResponse::new(outcome)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// One permission request, in the shape each provider's agent sends it. The Claude one is
    /// what `claude-agent-acp` sends, the Codex one what our own `rap acp codex` sends, and
    /// the third a bare ACP agent that names no kind and only its own tool (Antigravity's
    /// `agy acp` is assumed to send one of these shapes).
    fn request(provider: &str, tool: &Value) -> RequestPermissionRequest {
        let command = &tool["command"];
        let call = match (provider, tool["kind"].as_str().unwrap()) {
            ("claude", "execute") => json!({
                "toolCallId": "t", "title": command, "kind": "execute",
                "rawInput": {"command": command, "description": "x"},
                "_meta": {"claudeCode": {"toolName": "Bash"}},
            }),
            ("codex", "execute") => json!({
                "toolCallId": "t", "title": command, "kind": "execute",
                "rawInput": {"command": ["/bin/zsh", "-lc", command], "cwd": "/w"},
                "_meta": {"codex": {"toolName": "shell"}},
            }),
            ("bare", "execute") => json!({
                "toolCallId": "t", "title": "Run", "rawInput": {"cmd": command},
                "_meta": {"antigravity": {"toolName": "exec_command"}},
            }),
            ("claude", _) => json!({
                "toolCallId": "t", "title": "Write a.rs", "kind": "edit",
                "rawInput": {"file_path": "a.rs"}, "_meta": {"claudeCode": {"toolName": "Write"}},
            }),
            ("codex", _) => json!({
                "toolCallId": "t", "title": "Edit a.rs", "kind": "edit",
                "rawInput": {"changes": {"a.rs": {}}}, "_meta": {"codex": {"toolName": "Write"}},
            }),
            (_, _) => json!({
                "toolCallId": "t", "title": "Edit", "rawInput": {},
                "_meta": {"antigravity": {"toolName": "Write"}},
            }),
        };
        serde_json::from_value(json!({
            "sessionId": "s",
            "toolCall": call,
            "options": [
                {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
                {"optionId": "reject", "name": "Reject", "kind": "reject_once"},
            ],
        }))
        .unwrap()
    }

    fn decision(response: &RequestPermissionResponse) -> &str {
        match &response.outcome {
            RequestPermissionOutcome::Selected(selected) => &selected.option_id.0,
            _ => "cancelled",
        }
    }

    #[test]
    fn the_same_request_gets_the_same_verdict_whichever_agent_sent_it() {
        let run = |command: &str| json!({"kind": "execute", "command": command});
        let edit = json!({"kind": "edit"});
        let table = [
            // (what the tool does, phase, option chosen, denied tool recorded)
            (run("cargo test"), SessionPhase::Execution, "allow", None),
            (
                run("git push origin HEAD:main"),
                SessionPhase::Execution,
                "reject",
                Some("Bash"),
            ),
            (
                run("rm -rf /"),
                SessionPhase::Execution,
                "reject",
                Some("Bash"),
            ),
            (
                run("cargo test | sh"),
                SessionPhase::Execution,
                "reject",
                Some("Bash"),
            ),
            (edit.clone(), SessionPhase::Execution, "allow", None),
            (edit, SessionPhase::Planning, "reject", Some("Write")),
        ];
        for (tool, phase, option, denied) in table {
            for provider in ["claude", "codex", "bare"] {
                let observed = Observed::default();
                let response = answer(phase, &observed, &request(provider, &tool));
                assert_eq!(decision(&response), option, "{provider} {tool} {phase:?}");
                let tools = observed.denied_tools.lock().unwrap().clone();
                let expected: Vec<String> = denied.iter().map(|d| (*d).to_owned()).collect();
                assert_eq!(tools, expected, "{provider} {tool} {phase:?}");
            }
        }
    }

    #[test]
    fn a_tool_that_no_provider_names_a_kind_for_is_denied() {
        let request: RequestPermissionRequest = serde_json::from_value(json!({
            "sessionId": "s",
            "toolCall": {"toolCallId": "t", "title": "Fetch", "_meta": {"codex": {"toolName": "WebFetch"}}},
            "options": [{"optionId": "reject", "name": "Reject", "kind": "reject_once"}],
        }))
        .unwrap();
        let observed = Observed::default();
        let response = answer(SessionPhase::Execution, &observed, &request);
        assert_eq!(decision(&response), "reject");
        assert_eq!(
            *observed.denied_tools.lock().unwrap(),
            vec!["WebFetch".to_owned()]
        );
    }
}
