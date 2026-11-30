//! Golden command lines of every launch a provider can get. They pin the exact program and
//! arguments, so a change to how launches are built cannot alter them unnoticed. The
//! environment of a launch is the same for every provider: only the connection secret, which
//! the worker sets or removes (see `worker.rs`).

use std::path::{Path, PathBuf};

use super::driver::{LaunchMode, default_driver};
use super::{
    AttemptId, Claim, LaunchRequest, Provider, ProviderCommand, SessionId, SessionPhase, WorkId,
};

pub(super) fn request(
    provider: Provider,
    phase: SessionPhase,
    native_id: Option<&str>,
) -> LaunchRequest {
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

pub(super) fn argv(command: &ProviderCommand) -> Vec<&str> {
    std::iter::once(command.program.as_str())
        .chain(command.args.iter().map(String::as_str))
        .collect()
}

/// The command the selected driver builds, which is what the worker starts.
fn built(request: &LaunchRequest, mode: &LaunchMode<'_>) -> ProviderCommand {
    // The provider's own driver, whatever adapters this machine has.
    default_driver(request.claim.provider).command(request, mode)
}

pub(super) fn one_shot(request: &LaunchRequest, prompt: &str) -> ProviderCommand {
    built(request, &LaunchMode::OneShot { prompt })
}

pub(super) fn live(request: &LaunchRequest) -> ProviderCommand {
    built(request, &LaunchMode::Live)
}

pub(super) fn request_plan(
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

/// The policy JSON of a Claude Code execution launch in `/ws` on the fixed test machine. The
/// content is pinned in `claude_policy`'s own tests; here it is the one `--settings` argument.
pub(super) fn claude_settings() -> String {
    super::claude_policy::launch_for(Path::new("/ws")).args()[1].clone()
}

pub(super) const CLAUDE_TOOLS: &str = "Bash(rap:*),Bash(cargo:*),Bash(pnpm:*),Bash(just:*),Bash(git status:*),Bash(git diff:*),Bash(git log:*),Bash(git show:*),Bash(git add:*),Bash(git commit:*)";
pub(super) const CLAUDE_PLAN_TOOLS: &str = "Bash(rap:*),Read,Grep,Glob,Bash(ls:*),Bash(git status:*),Bash(git log:*),Bash(git diff:*),Bash(git show:*)";

mod claude;
mod codex;
