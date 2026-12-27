//! Codex.

use serde_json::Value;

use super::contract::{Agent, Reading, Signal};
use super::records;
use super::shared::{self, field};

pub(super) struct Codex;

impl Agent for Codex {
    fn name(&self) -> &'static str {
        "codex"
    }

    fn source(&self) -> &'static str {
        "codex"
    }

    fn read(&self, payload: &Value) -> Option<Reading> {
        // It replays a recorded call for review: nothing runs, and no end follows.
        if payload.get("review_only").and_then(Value::as_bool) == Some(true) {
            return None;
        }
        let turn = || {
            field(payload, "transcript_path")
                .map(records::codex_turn)
                .unwrap_or_default()
        };
        let signal = match shared::signal(payload, &["request_user_input"])? {
            // Codex runs this hook also when a reviewer of its own is about to answer.
            // Only rules of an administrator still ask the person then; hooks cannot tell.
            Signal::NeedsPermission(Some(tool)) if turn().reviews_itself => {
                Signal::UsesTool(plain(&tool))
            }
            Signal::NeedsPermission(tool) => Signal::NeedsPermission(tool.as_deref().map(plain)),
            // It can ask and go on. When it then stops, it is the answer that is missing.
            Signal::Finished if turn().question_open => Signal::NeedsReply,
            Signal::UsesTool(tool) => Signal::UsesTool(plain(&tool)),
            signal => signal,
        };
        shared::reading(payload, signal)
    }

    fn title(&self, payload: &Value) -> Option<String> {
        records::codex_title(field(payload, "session_id")?)
    }
}

/// Codex puts the group of a tool right in front of its name: `collaborationwait_agent`.
fn plain(tool: &str) -> String {
    ["collaboration", "message_user"]
        .iter()
        .find_map(|group| tool.strip_prefix(group))
        .filter(|name| !name.is_empty())
        .unwrap_or(tool)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_replayed_call_is_no_news() {
        let mut payload =
            json!({ "hook_event_name": "PreToolUse", "session_id": "s", "tool_name": "Bash" });
        assert!(Codex.read(&payload).is_some());
        payload["review_only"] = json!(true);
        assert!(Codex.read(&payload).is_none());
    }

    #[test]
    fn a_question_that_codex_answers_itself_does_not_wait_for_the_person() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("turn.jsonl");
        let asked = |reviewer: &str| {
            let turn =
                json!({ "type": "turn_context", "payload": { "approvals_reviewer": reviewer } });
            std::fs::write(&path, format!("{turn}\n")).unwrap();
            let payload = json!({ "hook_event_name": "PermissionRequest", "session_id": "s",
                "tool_name": "Bash", "transcript_path": path });
            Codex.read(&payload).unwrap().signal
        };
        assert_eq!(asked("auto_review"), Signal::UsesTool("Bash".into()));
        let waits = Signal::NeedsPermission(Some("Bash".into()));
        assert_eq!(asked("user"), waits);
        assert_eq!(asked("something new"), waits);
    }

    #[test]
    fn stopping_with_an_open_question_waits_for_the_answer() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("open.jsonl");
        let stopped = |last: Value| {
            std::fs::write(
                &path,
                format!("{}\n", json!({ "type": "response_item", "payload": last })),
            )
            .unwrap();
            let payload =
                json!({ "hook_event_name": "Stop", "session_id": "s", "transcript_path": path });
            Codex.read(&payload).unwrap().signal
        };
        let asked = json!({ "type": "function_call", "name": "request_user_input_async" });
        assert_eq!(stopped(asked), Signal::NeedsReply);
        let said = json!({ "type": "message", "role": "assistant" });
        assert_eq!(stopped(said), Signal::Finished);
    }

    #[test]
    fn tools_are_shown_without_their_group() {
        for (tool, shown) in [
            ("collaborationwait_agent", "wait_agent"),
            ("collaboration", "collaboration"),
            ("Bash", "Bash"),
        ] {
            assert_eq!(plain(tool), shown);
        }
    }
}
