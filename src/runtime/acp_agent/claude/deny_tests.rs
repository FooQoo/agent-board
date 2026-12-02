//! A denial refuses one tool call: Claude is told the board's reason, and its turn goes on.

use serde_json::{Value, json};

use super::*;

#[test]
fn a_denial_tells_claude_the_reason_and_lets_the_turn_go_on() {
    let mut claude = Claude {
        session: "S".into(),
        mode: "acceptEdits".into(),
        ..Claude::default()
    };
    claude.prompt("go");
    let request = json!({"type": "control_request", "request_id": "r1", "request": {
        "subtype": "can_use_tool", "tool_name": "Bash", "tool_use_id": "tu",
        "input": {"command": "node build.js"}}});
    claude.on_line(&request);
    let reason = "This was not allowed: `node build.js` (it is not one of the allowed commands).";
    let deny: Value = serde_json::from_str(&claude.answer("r1", false, Some(reason))[0]).unwrap();
    let body = &deny["response"]["response"];
    assert_eq!(body["behavior"], "deny");
    assert_eq!(body["message"], reason);
    // The denial ends this tool call only: the turn is not interrupted.
    assert_eq!(body["interrupt"], false);
    // The turn goes on: a later request in the same turn is still forwarded and answered.
    let next = json!({"type": "control_request", "request_id": "r2", "request": {
        "subtype": "can_use_tool", "tool_name": "Bash", "tool_use_id": "tu2",
        "input": {"command": "cargo test"}}});
    assert!(matches!(&claude.on_line(&next).events[..], [Event::Ask(_)]));
    let allow: Value = serde_json::from_str(&claude.answer("r2", true, None)[0]).unwrap();
    assert_eq!(allow["response"]["response"]["behavior"], "allow");
}
