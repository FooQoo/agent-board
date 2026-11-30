//! Telling that a turn failed on the provider's usage limit, and until when.

/// Where a rate limit with no reset time of its own is retried.
const LIMIT_RETRY_SECS: i64 = 300;

/// The wording of a usage limit in the text of a failed turn: the fake adapter's, and the
/// Claude CLI's own (`You've hit your limit`, `You've reached your ...`, `You're out of usage
/// credits`), which `claude-agent-acp` passes on as the error message.
fn is_usage_limit(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    [
        "usage limit",
        "rate limit",
        "limit reached",
        "hit your",
        "reached your",
        "out of usage",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase))
}

/// When a failed turn may be retried, if it failed on a usage limit. `claude-agent-acp` marks
/// such an error with `data.errorKind = "rate_limit"` and the CLI's own rate-limit record in
/// `data.rateLimit`, whose `resetsAt` is a time in seconds; without a reset time the retry is
/// `LIMIT_RETRY_SECS` away.
pub(super) fn usage_limit_until(error: &agent_client_protocol::Error, now: i64) -> Option<i64> {
    let data = error.data.as_ref();
    let marked =
        data.is_some_and(|d| d["errorKind"] == "rate_limit" || d.get("rateLimit").is_some());
    if !marked && !is_usage_limit(&error.message) {
        return None;
    }
    let reset = data
        .and_then(|d| d["rateLimit"]["resetsAt"].as_i64())
        // A time in milliseconds is read as such.
        .map(|t| if t > 10_000_000_000 { t / 1000 } else { t })
        .filter(|t| *t > now);
    Some(reset.unwrap_or(now + LIMIT_RETRY_SECS))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn error(message: &str, data: Option<Value>) -> agent_client_protocol::Error {
        let mut error = agent_client_protocol::Error::internal_error();
        error.message = message.to_owned();
        error.data = data;
        error
    }

    #[test]
    fn a_usage_limit_is_told_by_the_marker_or_the_wording() {
        let limit = |e| usage_limit_until(&e, 1_000);
        assert_eq!(
            limit(error("You've hit your usage limit.", None)),
            Some(1_300)
        );
        assert_eq!(
            limit(error("You've hit your limit - resets 3pm", None)),
            Some(1_300)
        );
        assert_eq!(
            limit(error("You're out of usage credits", None)),
            Some(1_300)
        );
        assert_eq!(limit(error("boom", None)), None);
        let marked = json!({"errorKind": "rate_limit", "rateLimit": {"resetsAt": 5_000}});
        assert_eq!(limit(error("Claude is busy", Some(marked))), Some(5_000));
        let past = json!({"errorKind": "rate_limit", "rateLimit": {"resetsAt": 10}});
        assert_eq!(limit(error("x", Some(past))), Some(1_300));
        let millis = json!({"rateLimit": {"resetsAt": 5_000_000_000_000_i64}});
        assert_eq!(limit(error("x", Some(millis))), Some(5_000_000_000));
        assert_eq!(limit(error("x", Some(json!({"errorKind": "other"})))), None);
    }
}
