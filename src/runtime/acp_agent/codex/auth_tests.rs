//! A Codex that is not signed in ends the turn as a failure that asks for authentication, and
//! a usage limit is told apart from it.

use serde_json::json;

use super::items::turn_end;
use super::*;

fn failed(info: &str, message: &str) -> TurnEnd {
    let turn = json!({"id": "t", "status": "failed",
        "error": {"message": message, "codexErrorInfo": info}});
    turn_end(&turn, Some(1_900_000_000))
}

fn failure(end: TurnEnd) -> Failure {
    match end {
        TurnEnd::Failed(failure) => failure,
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_unauthorized_turn_is_authentication_required_whatever_its_message_says() {
    let unauthorized = failure(failed("unauthorized", "something went wrong"));
    assert!(unauthorized.auth_required && !unauthorized.rate_limit);
    // The words of the message are enough where the error carries no kind.
    assert!(failure(failed("other", "Please log in with `codex login`")).auth_required);
}

#[test]
fn a_usage_limit_is_a_rate_limit_with_its_reset_time_and_not_authentication() {
    let limit = failure(failed("usageLimitExceeded", "You've hit your usage limit"));
    assert!(limit.rate_limit && !limit.auth_required);
    assert_eq!(limit.resets_at, Some(1_900_000_000));
}

#[test]
fn an_ordinary_failure_is_neither() {
    let other = failure(failed("other", "the sandbox refused"));
    assert!(!other.auth_required && !other.rate_limit);
}
