//! Telling that a turn failed on the provider's usage limit, and until when.

use chrono::{Local, NaiveDate, NaiveTime, TimeZone};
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

/// The reset time a message states in Codex's words, "… try again at Dec 4th, 2026 1:08 PM.",
/// or "… try again at 1:08 PM." for a time later the same day. Codex writes the time on this
/// machine's clock, so it is read in `zone`. Only a time after `now` counts.
fn reset_in_message<Tz: TimeZone>(message: &str, now: i64, zone: &Tz) -> Option<i64> {
    const MARK: &str = "try again at ";
    let start = message.to_ascii_lowercase().find(MARK)? + MARK.len();
    let words: Vec<&str> = message[start..].split_whitespace().take(5).collect();
    let clean = |word: &str| {
        word.trim_end_matches(|c: char| !c.is_ascii_alphanumeric())
            .to_owned()
    };
    let (date, time) = match words.as_slice() {
        [month, day, year, clock, half, ..] if day.ends_with(',') => {
            let day = clean(day);
            let day = day.trim_end_matches(|c: char| c.is_ascii_alphabetic());
            let date = NaiveDate::parse_from_str(
                &format!("{} {day} {}", clean(month), clean(year)),
                "%B %d %Y",
            )
            .ok()?;
            (date, format!("{clock} {}", clean(half)))
        }
        [clock, half, ..] => {
            let today = zone.timestamp_opt(now, 0).single()?.date_naive();
            (today, format!("{clock} {}", clean(half)))
        }
        _ => return None,
    };
    let time = NaiveTime::parse_from_str(&time, "%I:%M %p").ok()?;
    let at = zone
        .from_local_datetime(&date.and_time(time))
        .earliest()?
        .timestamp();
    (at > now).then_some(at)
}

/// When a failed turn may be retried, if it failed on a usage limit. A provider marks such an
/// error in `data` (see [`data_marks_limit`]) or says so in the message; the retry is at the
/// time the message states, else the time the data names, else `LIMIT_RETRY_SECS` away.
pub(super) fn usage_limit_until(error: &agent_client_protocol::Error, now: i64) -> Option<i64> {
    usage_limit_until_in(error, now, &Local)
}

fn usage_limit_until_in<Tz: TimeZone>(
    error: &agent_client_protocol::Error,
    now: i64,
    zone: &Tz,
) -> Option<i64> {
    let data = error.data.as_ref();
    let marked = data.is_some_and(data_marks_limit);
    if !marked && !is_usage_limit(&error.message) {
        return None;
    }
    let reset = reset_in_message(&error.message, now, zone)
        .or_else(|| data.and_then(|d| reset_time(d, now)));
    Some(reset.unwrap_or(now + LIMIT_RETRY_SECS))
}

/// What the log says when a turn ended on the provider's usage limit: why, and when the run
/// starts again, in `lang`. Japanese gives the time in this machine's time zone, where the board
/// and its user are; the provider's message keeps its own text.
pub(super) fn limit_text(
    error: &agent_client_protocol::Error,
    until: i64,
    lang: crate::foundation::lang::Lang,
) -> String {
    use crate::foundation::lang::Lang;
    let time = chrono::DateTime::from_timestamp(until, 0);
    let message = &error.message;
    match lang {
        Lang::En => {
            let at = time.map_or_else(
                || until.to_string(),
                |time| time.format("%Y-%m-%d %H:%M UTC").to_string(),
            );
            format!(
                "The provider's usage limit was reached ({message}). The run waits and starts \
                 again at {at}."
            )
        }
        Lang::Ja => {
            let at = time.map_or_else(
                || until.to_string(),
                |time| {
                    time.with_timezone(&chrono::Local)
                        .format("%Y-%m-%d %H:%M")
                        .to_string()
                },
            );
            format!(
                "プロバイダーの使用量の上限に達しました({message})。実行は待機し、{at} に再開します。"
            )
        }
    }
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

    /// The message of a real Codex usage limit, as the adapter passes it on.
    const CODEX_LIMIT: &str = "You\u{2019}ve hit your usage limit. Upgrade to Pro (https://chatgpt.com/explore/pro), visit https://chatgpt.com/codex/settings/usage to purchase more credits or try again at Dec 4th, 2026 1:08 PM.";

    fn at(text: &str, zone: &impl TimeZone) -> i64 {
        let time = chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M").unwrap();
        zone.from_local_datetime(&time).unwrap().timestamp()
    }

    #[test]
    fn a_codex_limit_waits_until_the_time_its_message_states() {
        let utc = chrono::Utc;
        let now = at("2026-12-01 18:41", &utc);
        let data = json!({"errorKind": "rate_limit"});
        let limit = |message: &str, data: Option<Value>, zone: &chrono::FixedOffset| {
            usage_limit_until_in(&error(message, data), now, zone)
        };
        let utc_zone = chrono::FixedOffset::east_opt(0).unwrap();
        assert_eq!(
            limit(CODEX_LIMIT, Some(data.clone()), &utc_zone),
            Some(at("2026-12-04 13:08", &utc))
        );
        // The time is on this machine's clock.
        let tokyo = chrono::FixedOffset::east_opt(9 * 3600).unwrap();
        assert_eq!(
            limit(CODEX_LIMIT, None, &tokyo),
            Some(at("2026-12-04 13:08", &tokyo))
        );
        // The message's time wins over a window's reset in the data.
        let window = json!({"errorKind": "rate_limit", "rateLimit": {"resetsAt": now + 60}});
        assert_eq!(
            limit(CODEX_LIMIT, Some(window), &utc_zone),
            Some(at("2026-12-04 13:08", &utc))
        );
        // Every ordinal, a full month name, and the morning.
        for (text, expected) in [
            ("try again at Jan 1st, 2027 12:05 AM.", "2027-01-01 00:05"),
            ("try again at Feb 2nd, 2027 9:30 AM", "2027-02-02 09:30"),
            ("try again at Mar 3rd, 2027 11:00 PM.", "2027-03-03 23:00"),
            (
                "try again at December 21st, 2026 12:00 PM.",
                "2026-12-21 12:00",
            ),
            ("Try again at Dec 11th, 2026 1:08 pm.", "2026-12-11 13:08"),
        ] {
            let message = format!("You've hit your usage limit. {text}");
            assert_eq!(
                limit(&message, None, &utc_zone),
                Some(at(expected, &utc)),
                "{text}"
            );
        }
        // A time later the same day carries no date.
        assert_eq!(
            limit(
                "You've hit your usage limit. Try again at 8:15 PM.",
                None,
                &utc_zone
            ),
            Some(at("2026-12-01 20:15", &utc))
        );
        // A time that cannot be read, or one in the past, falls back to the short wait.
        for message in [
            "You've hit your usage limit. Try again later.",
            "You've hit your usage limit. Try again at Smarch 4th, 2026 1:08 PM.",
            "You've hit your usage limit. Try again at Nov 30th, 2026 1:08 PM.",
        ] {
            assert_eq!(
                limit(message, None, &utc_zone),
                Some(now + LIMIT_RETRY_SECS),
                "{message}"
            );
        }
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
