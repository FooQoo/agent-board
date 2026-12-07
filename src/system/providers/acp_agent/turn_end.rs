//! The reply to `session/prompt` when the turn ends: its `stopReason`, or the error of a turn
//! that failed. The turn's usage goes with it, in `usage`, or in the error's `data.usage`.

use agent_client_protocol::Error;
use serde_json::{Value, json};

use super::actor::{Reply, error};
use super::translate::{Tokens, TurnEnd};

/// Answer the turn's prompt with how it ended and what it used.
pub(super) fn respond(reply: Reply, end: TurnEnd, usage: Option<Tokens>) {
    let usage = usage.map(Tokens::to_acp);
    let _ = match end {
        TurnEnd::Stopped(reason) => {
            let mut body = json!({ "stopReason": reason });
            if let Some(usage) = usage {
                body["usage"] = usage;
            }
            reply.respond(body)
        }
        TurnEnd::Failed(failure) => {
            let mut e = error(failure.message);
            if failure.auth_required {
                let message = std::mem::take(&mut e.message);
                e = Error::auth_required();
                e.message = message;
            }
            let mut data = serde_json::Map::new();
            if failure.rate_limit {
                data.insert("errorKind".into(), json!("rate_limit"));
                if let Some(at) = failure.resets_at {
                    data.insert("rateLimit".into(), json!({ "resetsAt": at }));
                }
            }
            if let Some(usage) = usage {
                data.insert("usage".into(), usage);
            }
            if !data.is_empty() {
                e = e.data(Value::Object(data));
            }
            reply.respond_with_error(e)
        }
    };
}
