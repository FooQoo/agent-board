//! Telling that a turn failed on the provider's usage limit, and until when.

use serde_json::Value;

/// Where a rate limit with no reset time of its own is retried.
const LIMIT_RETRY_SECS: i64 = 300;

/// The wording of a usage limit in the text of a failed turn: the fake adapter's, the Claude
/// CLI's own (`You've hit your limit`, `You've reached your ...`, `You're out of usage
/// credits`), and the plain words other providers use for a quota or a rate limit.
fn is_usage_limit(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    [
        "usage limit",
        "rate limit",
        "rate-limit",
        "limit reached",
        "hit your",
        "reached your",
        "out of usage",
        "too many requests",
        "quota",
        "resource exhausted",
        "resource_exhausted",
        "exceeded your",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase))
}

/// The kinds a JSON-RPC error names in its `data` for a limit, compared in lower case with
/// `-` and spaces read as `_`.
const LIMIT_KINDS: &[&str] = &[
    "rate_limit",
    "rate_limited",
    "ratelimit",
    "rate_limit_exceeded",
    "usage_limit",
    "usage_limit_exceeded",
    "quota",
    "quota_exceeded",
    "insufficient_quota",
    "resource_exhausted",
    "too_many_requests",
];

/// The fields of `data` that may name the kind of the error.
const KIND_KEYS: &[&str] = &[
    "errorKind",
    "error_kind",
    "kind",
    "type",
    "reason",
    "status",
    "code",
];

/// Whether the error data marks a limit: a kind from [`LIMIT_KINDS`], an HTTP status of 429, or
/// the rate-limit record that an ACP adapter may send.
fn data_marks_limit(data: &Value) -> bool {
    if data.get("rateLimit").is_some() {
        return true;
    }
    KIND_KEYS.iter().any(|key| match data.get(*key) {
        Some(Value::String(kind)) => {
            let kind = kind.to_ascii_lowercase().replace(['-', ' '], "_");
            LIMIT_KINDS.contains(&kind.as_str()) || kind == "429"
        }
        Some(Value::Number(code)) => code.as_i64() == Some(429),
        _ => false,
    }) || data.get("statusCode").and_then(Value::as_i64) == Some(429)
}

/// A time in seconds since the epoch; one in milliseconds is read as such.
fn epoch_seconds(value: &Value) -> Option<i64> {
    let time = value.as_i64()?;
    Some(if time > 10_000_000_000 {
        time / 1000
    } else {
        time
    })
}

/// When the limit lifts, from the fields providers use: an absolute time (`resetsAt`,
/// `resetAt`, `retryAt`, also inside `rateLimit` and `error`), or a wait (`retryAfter` in
/// seconds, `retryAfterMs`). Only a time after `now` counts.
fn reset_time(data: &Value, now: i64) -> Option<i64> {
    let places = [data, &data["rateLimit"], &data["error"]];
    let absolute = places.iter().find_map(|place| {
        ["resetsAt", "resetAt", "reset_at", "retryAt", "retry_at"]
            .iter()
            .find_map(|key| epoch_seconds(&place[*key]))
    });
    let relative = places.iter().find_map(|place| {
        ["retryAfter", "retry_after", "retryAfterSeconds"]
            .iter()
            .find_map(|key| place[*key].as_i64())
            .or_else(|| {
                ["retryAfterMs", "retry_after_ms"]
                    .iter()
                    .find_map(|key| place[*key].as_i64())
                    .map(|ms| (ms + 999) / 1000)
            })
            .map(|wait| now.saturating_add(wait))
    });
    absolute.or(relative).filter(|time| *time > now)
}

/// When a failed turn may be retried, if it failed on a usage limit. A provider marks such an
/// error in `data` (see [`data_marks_limit`]) or says so in the message; the retry is at the
/// time the error names, else `LIMIT_RETRY_SECS` away.
pub(super) fn usage_limit_until(error: &agent_client_protocol::Error, now: i64) -> Option<i64> {
    let data = error.data.as_ref();
    let marked = data.is_some_and(data_marks_limit);
    if !marked && !is_usage_limit(&error.message) {
        return None;
    }
    let reset = data.and_then(|d| reset_time(d, now));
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

    #[test]
    fn other_providers_name_a_limit_by_kind_status_or_wording_and_a_wait_or_a_time() {
        let limit = |e| usage_limit_until(&e, 1_000);
        // A kind in the data, with the wait in seconds.
        let waits = json!({"kind": "rate_limit", "retryAfter": 120});
        assert_eq!(limit(error("Try later", Some(waits))), Some(1_120));
        // Kinds are compared in any case, with a dash for the underscore.
        let kind = json!({"type": "Quota-Exceeded", "retryAfterMs": 90_500});
        assert_eq!(limit(error("Nope", Some(kind))), Some(1_091));
        // An HTTP status of 429, with an absolute time in milliseconds.
        let status = json!({"statusCode": 429, "retryAt": 7_000_000_000_000_i64});
        assert_eq!(limit(error("Failed", Some(status))), Some(7_000_000_000));
        let nested = json!({"status": 429, "error": {"resetAt": 9_000}});
        assert_eq!(limit(error("Failed", Some(nested))), Some(9_000));
        // The wording alone, and a time in the past.
        assert_eq!(
            limit(error("Quota exceeded for this account", None)),
            Some(1_300)
        );
        assert_eq!(limit(error("Too many requests", None)), Some(1_300));
        let past = json!({"kind": "usage_limit", "retryAt": 5});
        assert_eq!(limit(error("x", Some(past))), Some(1_300));
        // A kind that is not a limit stays a failure.
        assert_eq!(
            limit(error(
                "Boom",
                Some(json!({"kind": "internal", "status": 500}))
            )),
            None
        );
        assert_eq!(limit(error("Boom", Some(json!({"retryAfter": 5})))), None);
    }
}
