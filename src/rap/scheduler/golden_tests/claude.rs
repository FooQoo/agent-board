use std::path::PathBuf;

use super::*;

#[test]
fn claude_one_shot_launches() {
    let settings = claude_settings();
    use Provider::ClaudeCode as P;
    let exec = one_shot(&request(P, SessionPhase::Execution, None), "go");
    assert_eq!(
        argv(&exec),
        [
            "claude",
            "-p",
            "--settings",
            &settings,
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
            "--settings",
            &settings,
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
    let settings = claude_settings();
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
            "--settings",
            &settings,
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
            "--settings",
            &settings,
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

#[test]
fn claude_execution_falls_back_to_the_allow_list_when_the_sandbox_is_unavailable() {
    use crate::rap::scheduler::claude_policy::tests::set_support;
    set_support(Err("bwrap is missing".into()));
    let exec = one_shot(
        &request(Provider::ClaudeCode, SessionPhase::Execution, None),
        "go",
    );
    let args = argv(&exec);
    let at = |flag: &str| args.iter().position(|a| *a == flag).unwrap();
    assert_eq!(&args[..3], ["claude", "-p", "--allowedTools"]);
    assert!(args[3].starts_with(CLAUDE_TOOLS));
    assert!(args[3].contains("Bash(git push:*)"));
    assert!(args[at("--settings") + 1].contains("\"deny\""));
    assert!(!args[at("--settings") + 1].contains("sandbox"));
    assert!(at("--settings") < at("--permission-mode"));
    assert_eq!(args[args.len() - 1], "go");
    assert_eq!(args[at("--permission-mode") + 1], "acceptEdits");
}
