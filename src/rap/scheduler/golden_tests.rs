//! Golden command lines of every launch a provider can get. They pin the exact program and
//! arguments, so a change to how launches are built cannot alter them unnoticed. The
//! environment of a launch is the same for every provider: only the connection secret, which
//! the worker sets or removes (see `worker.rs`).

use std::path::PathBuf;

use super::live::{Kind, command_of};
use super::{
    AttemptId, Claim, LaunchRequest, Provider, ProviderCommand, SessionId, SessionPhase, WorkId,
    build_provider_command, build_request_plan_command,
};

fn request(provider: Provider, phase: SessionPhase, native_id: Option<&str>) -> LaunchRequest {
    LaunchRequest {
        claim: Claim {
            work_id: WorkId(1),
            session_id: SessionId(1),
            attempt_id: AttemptId(1),
            epoch: 1,
            phase,
            provider,
            workspace: PathBuf::from("/ws"),
            contract_id: None,
            native_id: native_id.map(str::to_owned),
        },
        contract_document: None,
        is_direct_execution: false,
        connection_secret: None,
    }
}

fn argv(command: &ProviderCommand) -> Vec<&str> {
    std::iter::once(command.program.as_str())
        .chain(command.args.iter().map(String::as_str))
        .collect()
}

const CLAUDE_TOOLS: &str = "Bash(rap:*),Bash(cargo:*),Bash(pnpm:*),Bash(just:*),Bash(git status:*),Bash(git diff:*),Bash(git log:*),Bash(git show:*),Bash(git add:*),Bash(git commit:*)";
const CLAUDE_PLAN_TOOLS: &str = "Bash(rap:*),Read,Grep,Glob,Bash(ls:*),Bash(git status:*),Bash(git log:*),Bash(git diff:*),Bash(git show:*)";

#[test]
fn claude_one_shot_launches() {
    use Provider::ClaudeCode as P;
    let exec = build_provider_command(&request(P, SessionPhase::Execution, None), "go");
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
    let plan = build_provider_command(&request(P, SessionPhase::Planning, None), "go");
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
    let resume = build_provider_command(&request(P, SessionPhase::Execution, Some("sid")), "go");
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
    let plan_resume =
        build_provider_command(&request(P, SessionPhase::Planning, Some("sid")), "go");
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
    let exec = command_of(
        Kind::Claude,
        &request(Provider::ClaudeCode, SessionPhase::Execution, None),
    );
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
    let resume = command_of(
        Kind::Claude,
        &request(Provider::ClaudeCode, SessionPhase::Execution, Some("sid")),
    );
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
    let fresh = build_request_plan_command(Provider::ClaudeCode, None, &ws, &data, "brief");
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
    let resumed =
        build_request_plan_command(Provider::ClaudeCode, Some("sid"), &ws, &data, "brief");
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
fn codex_one_shot_launches() {
    use Provider::Codex as P;
    let exec = build_provider_command(&request(P, SessionPhase::Execution, None), "go");
    assert_eq!(
        argv(&exec),
        [
            "codex",
            "exec",
            "--json",
            "-s",
            "workspace-write",
            "-C",
            "/ws",
            "go"
        ]
    );
    let plan = build_provider_command(&request(P, SessionPhase::Planning, None), "go");
    assert_eq!(
        argv(&plan),
        [
            "codex",
            "exec",
            "--json",
            "-s",
            "read-only",
            "-C",
            "/ws",
            "go"
        ]
    );
    let resume = build_provider_command(&request(P, SessionPhase::Execution, Some("tid")), "go");
    assert_eq!(
        argv(&resume),
        [
            "codex",
            "exec",
            "resume",
            "-c",
            "sandbox_mode=\"workspace-write\"",
            "tid",
            "--json",
            "go"
        ]
    );
    let plan_resume =
        build_provider_command(&request(P, SessionPhase::Planning, Some("tid")), "go");
    assert_eq!(
        argv(&plan_resume),
        [
            "codex",
            "exec",
            "resume",
            "-c",
            "sandbox_mode=\"read-only\"",
            "tid",
            "--json",
            "go"
        ]
    );
}

#[test]
fn codex_live_launch_is_the_app_server_for_fresh_and_resumed_runs() {
    for native_id in [None, Some("tid")] {
        let command = command_of(
            Kind::Codex,
            &request(Provider::Codex, SessionPhase::Execution, native_id),
        );
        assert_eq!(
            argv(&command),
            ["codex", "app-server", "--listen", "stdio://"]
        );
    }
}

#[test]
fn codex_request_plan_launches() {
    let ws = PathBuf::from("/ws");
    let data = PathBuf::from("/data");
    let fresh = build_request_plan_command(Provider::Codex, None, &ws, &data, "brief");
    assert_eq!(
        argv(&fresh),
        [
            "codex",
            "exec",
            "--json",
            "-s",
            "workspace-write",
            "--add-dir",
            "/data",
            "-C",
            "/ws",
            "brief"
        ]
    );
    let resumed = build_request_plan_command(Provider::Codex, Some("tid"), &ws, &data, "brief");
    assert_eq!(
        argv(&resumed),
        ["codex", "exec", "resume", "tid", "--json", "brief"]
    );
}
