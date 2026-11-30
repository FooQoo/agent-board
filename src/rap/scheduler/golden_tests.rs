//! Golden command lines of every launch a provider can get. They pin the exact program and
//! arguments, so a change to how launches are built cannot alter them unnoticed. The
//! environment of a launch is the same for every provider: only the connection secret, which
//! the worker sets or removes (see `worker.rs`).

use std::path::{Path, PathBuf};

use super::driver::{LaunchMode, select_driver};
use super::{
    AttemptId, Claim, LaunchRequest, Provider, ProviderCommand, SessionId, SessionPhase, WorkId,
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

/// The command the selected driver builds, which is what the worker starts.
fn built(request: &LaunchRequest, mode: &LaunchMode<'_>) -> ProviderCommand {
    select_driver(request.claim.provider, request.claim.phase, mode).command(request, mode)
}

fn one_shot(request: &LaunchRequest, prompt: &str) -> ProviderCommand {
    built(request, &LaunchMode::OneShot { prompt })
}

fn live(request: &LaunchRequest) -> ProviderCommand {
    built(request, &LaunchMode::Live)
}

fn request_plan(
    provider: Provider,
    native_id: Option<&str>,
    workspace: &Path,
    data_dir: &Path,
    brief: &str,
) -> ProviderCommand {
    let mut request = request(provider, SessionPhase::Planning, native_id);
    request.claim.workspace = workspace.to_path_buf();
    built(&request, &LaunchMode::RequestPlan { brief, data_dir })
}

const CLAUDE_TOOLS: &str = "Bash(rap:*),Bash(cargo:*),Bash(pnpm:*),Bash(just:*),Bash(git status:*),Bash(git diff:*),Bash(git log:*),Bash(git show:*),Bash(git add:*),Bash(git commit:*)";
const CLAUDE_PLAN_TOOLS: &str = "Bash(rap:*),Read,Grep,Glob,Bash(ls:*),Bash(git status:*),Bash(git log:*),Bash(git diff:*),Bash(git show:*)";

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

#[test]
fn codex_one_shot_launches() {
    use Provider::Codex as P;
    let exec = one_shot(&request(P, SessionPhase::Execution, None), "go");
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
    let plan = one_shot(&request(P, SessionPhase::Planning, None), "go");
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
    let resume = one_shot(&request(P, SessionPhase::Execution, Some("tid")), "go");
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
    let plan_resume = one_shot(&request(P, SessionPhase::Planning, Some("tid")), "go");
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
        let command = live(&request(
            Provider::Codex,
            SessionPhase::Execution,
            native_id,
        ));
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
    let fresh = request_plan(Provider::Codex, None, &ws, &data, "brief");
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
    let resumed = request_plan(Provider::Codex, Some("tid"), &ws, &data, "brief");
    assert_eq!(
        argv(&resumed),
        ["codex", "exec", "resume", "tid", "--json", "brief"]
    );
}
