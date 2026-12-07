//! The usage the agent reports, heard on the connection: `usage_update` notifications while the
//! session runs, and the usage of each turn in the reply to `session/prompt` (or, for a turn that
//! failed, in the error's `data.usage`, as our own agents add it). An agent that reports nothing
//! leaves the attempt without a usage.

use crate::system::execution::output::Observed;
use crate::system::runs::usage::Tokens;
use agent_client_protocol::v1::schema::{PromptResponse, SessionNotification, SessionUpdate};

fn tally(
    observed: &Observed,
) -> std::sync::MutexGuard<'_, crate::system::execution::usage::UsageTally> {
    observed.usage.lock().unwrap_or_else(|e| e.into_inner())
}

/// Hear a `usage_update` notification.
pub(super) fn hear_update(observed: &Observed, notification: &SessionNotification) {
    if !matches!(notification.update, SessionUpdate::UsageUpdate(_)) {
        return;
    }
    if let Ok(update) = serde_json::to_value(&notification.update) {
        tally(observed).update(&update);
    }
}

/// A turn ended with this reply.
pub(super) fn turn_answered(observed: &Observed, response: &PromptResponse) {
    let tokens = response
        .usage
        .as_ref()
        .and_then(|usage| serde_json::to_value(usage).ok())
        .and_then(|usage| Tokens::from_acp(&usage));
    tally(observed).turn_ended(tokens);
}

/// A turn ended with this error.
pub(super) fn turn_failed(observed: &Observed, error: &agent_client_protocol::Error) {
    let tokens = error
        .data
        .as_ref()
        .and_then(|data| data.get("usage"))
        .and_then(Tokens::from_acp);
    tally(observed).turn_ended(tokens);
}

#[cfg(test)]
mod tests {
    use agent_client_protocol::v1::schema::StopReason;
    use serde_json::{Value, json};

    use super::*;

    fn notification(update: Value) -> SessionNotification {
        serde_json::from_value(json!({"sessionId": "s", "update": update})).unwrap()
    }

    #[test]
    fn the_usage_of_turns_and_the_cost_of_the_session_are_heard() {
        let observed = Observed::default();
        hear_update(
            &observed,
            &notification(
                json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "hi"}}),
            ),
        );
        assert_eq!(observed.changed_usage(), None);

        let reply: PromptResponse = serde_json::from_value(json!({
            "stopReason": "end_turn",
            "usage": {"totalTokens": 17, "inputTokens": 3, "outputTokens": 4, "cachedReadTokens": 10},
        }))
        .unwrap();
        assert_eq!(reply.stop_reason, StopReason::EndTurn);
        turn_answered(&observed, &reply);
        hear_update(
            &observed,
            &notification(json!({
                "sessionUpdate": "usage_update", "used": 9, "size": 100,
                "cost": {"amount": 0.42, "currency": "USD"},
            })),
        );
        let mut error = agent_client_protocol::Error::internal_error();
        error = error.data(json!({"usage": {"inputTokens": 1, "outputTokens": 1}}));
        turn_failed(&observed, &error);

        let usage = observed.changed_usage().unwrap();
        assert_eq!(usage.tokens.input, 4);
        assert_eq!(usage.tokens.output, 5);
        assert_eq!(usage.tokens.cache_read, 10);
        assert_eq!(usage.cost.unwrap().amount, 0.42);
    }

    #[test]
    fn a_reply_without_a_usage_leaves_the_attempt_without_one() {
        let observed = Observed::default();
        turn_answered(&observed, &PromptResponse::new(StopReason::EndTurn));
        turn_failed(&observed, &agent_client_protocol::Error::internal_error());
        assert_eq!(observed.changed_usage(), None);
    }
}
