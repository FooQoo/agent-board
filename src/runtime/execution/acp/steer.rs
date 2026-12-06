//! Taking a note into the running turn through the provider's `_session/steering` extension.

use std::collections::VecDeque;
use std::time::Duration;

use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::{Agent, ErrorCode, UntypedMessage};
use serde_json::{Value, json};

use crate::runtime::execution::live::LiveError;

/// How long a steering request waits for its reply.
const STEER_WAIT: Duration = Duration::from_secs(20);

/// The name of the outcome in a steering reply: `{"outcome": "injected"}` or
/// `{"outcome": {"type": "injected"}}`.
fn outcome_of(reply: &Value) -> Option<&str> {
    let outcome = reply.get("outcome")?;
    outcome
        .as_str()
        .or_else(|| outcome.get("type").and_then(Value::as_str))
}

/// Steer `text` into the running turn. A turn that cannot take it leaves it queued for the
/// next one.
pub(super) async fn steer(
    cx: &ConnectionTo<Agent>,
    session: &str,
    text: &str,
    queue: &mut VecDeque<String>,
) -> Result<(), LiveError> {
    let params = json!({
        "sessionId": session,
        "prompt": [{"type": "text", "text": text}],
        "_meta": {"steering": {"idleBehavior": "promptRequired"}},
    });
    let request =
        UntypedMessage::new("_session/steering", params).map_err(|_| LiveError::Closed)?;
    let reply = tokio::time::timeout(STEER_WAIT, cx.send_request(request).block_task()).await;
    match reply {
        Ok(Ok(reply)) => match outcome_of(&reply) {
            Some("promptRequired") => {
                queue.push_back(text.to_owned());
                Ok(())
            }
            Some("failed") => Err(LiveError::Closed),
            _ => Ok(()),
        },
        Ok(Err(error)) if error.code == ErrorCode::METHOD_NOT_FOUND => Err(LiveError::NotReady),
        _ => Err(LiveError::Closed),
    }
}
