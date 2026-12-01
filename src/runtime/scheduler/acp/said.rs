//! The agent's own words, kept as they arrive: the plan of a planning session.

use agent_client_protocol::v1::schema::SessionNotification;
use serde_json::Value;

use crate::runtime::scheduler::output::Observed;

/// Keep the text of the agent's message chunks: the plan of a planning session.
pub(super) fn keep_text(observed: &Observed, update: &SessionNotification) {
    /// More than a plan can need; the rest is dropped.
    const LIMIT: usize = 256 * 1024;
    let Ok(value) = serde_json::to_value(update) else {
        return;
    };
    if value
        .pointer("/update/sessionUpdate")
        .and_then(Value::as_str)
        != Some("agent_message_chunk")
    {
        return;
    }
    if let Some(text) = value
        .pointer("/update/content/text")
        .and_then(Value::as_str)
    {
        let mut said = observed
            .agent_text
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if said.len() < LIMIT {
            said.push_str(text);
        }
    }
}
