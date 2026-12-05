//! The JSON and text the hook hands back to the agent.

/// The hook's JSON for `event` with `context` as the agent's added context.
pub(crate) fn output(event: &str, context: &str) -> String {
    serde_json::json!({"hookSpecificOutput":{"hookEventName":event,"additionalContext":context}})
        .to_string()
}
