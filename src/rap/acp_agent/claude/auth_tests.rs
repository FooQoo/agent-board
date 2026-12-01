//! A Claude Code that is not signed in ends the turn as a failure that asks for authentication,
//! and a usage limit keeps its reset time.

use serde_json::json;

use super::*;

fn failure_of(claude: &mut Claude, line: &Value) -> Failure {
    let mut events = claude.on_line(line).events;
    match (events.pop(), events.is_empty()) {
        (Some(Event::TurnEnd(TurnEnd::Failed(failure))), true) => failure,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_turn_that_fails_on_authentication_is_authentication_required() {
    // The shape of a signed-out CLI: the assistant line carries the error, then the result.
    let mut claude = Claude::default();
    let message = json!({"type": "assistant", "error": "authentication_failed",
        "message": {"content": [{"type": "text", "text": "Invalid API key · Please run /login"}]}});
    assert!(claude.on_line(&message).events.len() <= 1);
    let result = json!({"type": "result", "is_error": true, "result": "an unrelated words"});
    assert!(failure_of(&mut claude, &result).auth_required);
    // It is for that turn only.
    let next = json!({"type": "result", "is_error": true, "result": "the build failed"});
    assert!(!failure_of(&mut claude, &next).auth_required);
}

#[test]
fn the_words_of_a_signed_out_cli_are_enough() {
    for text in ["Invalid API key · Please run /login", "Not logged in"] {
        let mut claude = Claude::default();
        let result = json!({"type": "result", "is_error": true, "result": text});
        assert!(failure_of(&mut claude, &result).auth_required, "{text}");
    }
}

#[test]
fn a_usage_limit_is_a_rate_limit_with_its_reset_time_and_not_authentication() {
    let mut claude = Claude::default();
    let limit = json!({"type": "rate_limit_event",
        "rate_limit_info": {"status": "rejected", "resetsAt": 1_900_000_000}});
    claude.on_line(&limit);
    let result = json!({"type": "result", "is_error": true, "result": "You've hit your limit"});
    let failure = failure_of(&mut claude, &result);
    assert!(failure.rate_limit && !failure.auth_required);
    assert_eq!(failure.resets_at, Some(1_900_000_000));
}
