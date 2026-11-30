use std::path::PathBuf;

use super::*;

#[test]
fn claude_one_shot_launches() {
    use Provider::ClaudeCode as P;
    let exec = one_shot(&request(P, SessionPhase::Execution, None), "go");
    assert_eq!(
        argv(&exec),
        [
            "claude",
            "-p",
            "--allowedTools",
            CLAUDE_TOOLS,
            "--permission-mode",
            "acceptEdits",
            "--output-format",
            "stream-json",
            "--verbose",
            "go"
        ]
    );
    let plan = one_shot(&request(P, SessionPhase::Planning, None), "go");
    assert_eq!(
        argv(&plan),
        [
            "claude",
            "-p",
            "--permission-mode",
            "plan",
            "--output-format",
            "stream-json",
            "--verbose",
            "go"
        ]
    );
    let resume = one_shot(&request(P, SessionPhase::Execution, Some("sid")), "go");
    assert_eq!(
        argv(&resume),
        [
            "claude",
            "-p",
            "--resume",
            "sid",
            "--allowedTools",
            CLAUDE_TOOLS,
            "--permission-mode",
            "acceptEdits",
            "--output-format",
            "stream-json",
            "--verbose",
            "go"
        ]
    );
    let plan_resume = one_shot(&request(P, SessionPhase::Planning, Some("sid")), "go");
    assert_eq!(
        argv(&plan_resume),
        [
            "claude",
            "-p",
            "--resume",
            "sid",
            "--permission-mode",
            "plan",
            "--output-format",
            "stream-json",
            "--verbose",
            "go"
        ]
    );
}

#[test]
fn claude_live_launches() {
    let exec = live(&request(
        Provider::ClaudeCode,
        SessionPhase::Execution,
        None,
    ));
    assert_eq!(
        argv(&exec),
        [
            "claude",
            "-p",
            "--allowedTools",
            CLAUDE_TOOLS,
            "--permission-mode",
            "acceptEdits",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose"
        ]
    );
    let resume = live(&request(
        Provider::ClaudeCode,
        SessionPhase::Execution,
        Some("sid"),
    ));
    assert_eq!(
        argv(&resume),
        [
            "claude",
            "-p",
            "--resume",
            "sid",
            "--allowedTools",
            CLAUDE_TOOLS,
            "--permission-mode",
            "acceptEdits",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose"
        ]
    );
}

#[test]
fn claude_request_plan_launches() {
    let ws = PathBuf::from("/ws");
    let data = PathBuf::from("/data");
    let fresh = request_plan(Provider::ClaudeCode, None, &ws, &data, "brief");
    assert_eq!(
        argv(&fresh),
        [
            "claude",
            "-p",
            "--allowedTools",
            CLAUDE_PLAN_TOOLS,
            "--permission-mode",
            "plan",
            "--output-format",
            "stream-json",
            "--verbose",
            "--",
            "brief"
        ]
    );
    let resumed = request_plan(Provider::ClaudeCode, Some("sid"), &ws, &data, "brief");
    assert_eq!(
        argv(&resumed),
        [
            "claude",
            "-p",
            "--resume",
            "sid",
            "--allowedTools",
            CLAUDE_PLAN_TOOLS,
            "--permission-mode",
            "plan",
            "--output-format",
            "stream-json",
            "--verbose",
            "--",
            "brief"
        ]
    );
}
