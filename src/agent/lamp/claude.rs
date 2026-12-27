//! Claude Code. It tells more than the board shows: a plan to approve, a form to
//! fill in, and a turn that failed all wait for the person, so they need a reply.

use serde_json::Value;

use super::contract::{Agent, Reading, Signal};
use super::records;
use super::shared::{self, field};

pub(super) struct Claude;

impl Agent for Claude {
    fn name(&self) -> &'static str {
        "claude"
    }

    fn source(&self) -> &'static str {
        "claude-code"
    }

    fn read(&self, payload: &Value) -> Option<Reading> {
        let signal = match field(payload, "hook_event_name")? {
            "PostToolUseFailure" | "PermissionDenied" => Signal::Thinking,
            "Elicitation" | "StopFailure" => Signal::NeedsReply,
            "Notification" => match field(payload, "notification_type")? {
                "permission_prompt" => Signal::NeedsPermission(None),
                "elicitation_dialog" | "elicitation_url_dialog" | "agent_needs_input" => {
                    Signal::NeedsReply
                }
                _ => return None,
            },
            _ => shared::signal(payload, &["AskUserQuestion", "ExitPlanMode"])?,
        };
        shared::reading(payload, signal)
    }

    fn title(&self, payload: &Value) -> Option<String> {
        field(payload, "session_title")
            .map(Into::into)
            .or_else(|| records::claude_title(field(payload, "transcript_path")?))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn signal(event: &str, more: Value) -> Option<Signal> {
        let mut payload = json!({ "hook_event_name": event, "session_id": "s" });
        for (key, value) in more.as_object().unwrap() {
            payload[key] = value.clone();
        }
        Claude.read(&payload).map(|reading| reading.signal)
    }

    #[test]
    fn whatever_else_waits_for_the_person_needs_a_reply() {
        let tool = |event, tool| signal(event, json!({ "tool_name": tool }));
        let notice = |kind| signal("Notification", json!({ "notification_type": kind }));
        for waits in [
            tool("PreToolUse", "ExitPlanMode"),
            tool("PermissionRequest", "ExitPlanMode"),
            tool("PermissionRequest", "AskUserQuestion"),
            notice("elicitation_dialog"),
            notice("agent_needs_input"),
            signal("Elicitation", json!({})),
            signal("StopFailure", json!({ "error": "rate_limit" })),
        ] {
            assert_eq!(waits, Some(Signal::NeedsReply));
        }
        assert_eq!(
            notice("permission_prompt"),
            Some(Signal::NeedsPermission(None))
        );
    }

    #[test]
    fn a_refused_or_failed_tool_goes_on() {
        for event in ["PostToolUseFailure", "PermissionDenied"] {
            assert_eq!(
                signal(event, json!({ "tool_name": "Bash" })),
                Some(Signal::Thinking)
            );
        }
    }

    #[test]
    fn idle_notices_and_other_events_say_nothing() {
        assert_eq!(
            signal(
                "Notification",
                json!({ "notification_type": "idle_prompt" })
            ),
            None
        );
        assert_eq!(signal("Notification", json!({})), None);
        assert_eq!(signal("PreCompact", json!({})), None);
    }

    #[test]
    fn a_name_the_user_chose_comes_with_the_payload() {
        assert_eq!(
            Claude.title(&json!({ "session_title": "Mine" })).as_deref(),
            Some("Mine")
        );
        assert_eq!(Claude.title(&json!({})), None);
    }
}
