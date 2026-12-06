//! Our own ACP agents as the adapter of every Claude and Codex launch. The adapter is the
//! board's own binary started again as `agboard acp codex` or `agboard acp claude` (see `acp_agent`),
//! so there is nothing to install and no Node: the child speaks the provider's own CLI
//! interface to the official CLI and ACP to the board's client, which is the client of every
//! ACP launch.
//!
//! A session saved before the ACP client took over resumes on it as it is: the Claude session
//! id and the Codex thread id are the ACP session ids. Where the board cannot find its own
//! binary the launch fails to start with the name `agboard` in the error.

use std::path::PathBuf;

use super::Permissions;
use crate::system::providers::acp_agent::{CLAUDE_LAUNCH, CODEX_FLAGS};
use crate::system::scheduler::Provider;
use crate::system::scheduler::runner::LaunchRequest;
use crate::system::store::SessionPhase;

/// The binary to start as the agent: the path in `AGBOARD_ACP_SELF` (for tests and for a binary
/// that was moved), else the running binary. `None` when it cannot be found.
pub(in crate::system::execution) fn program() -> Option<PathBuf> {
    match std::env::var_os(crate::env_name!("ACP_SELF")).filter(|p| !p.is_empty()) {
        Some(path) => Some(PathBuf::from(path)).filter(|p| p.is_file()),
        None => std::env::current_exe().ok().filter(|p| p.is_file()),
    }
}

/// The arguments that make the binary the agent of `provider`.
pub(super) fn args(provider: Provider) -> Vec<String> {
    let name = match provider {
        Provider::Codex => "codex",
        Provider::ClaudeCode => "claude",
        // An external provider has its own command (see `external`).
        Provider::External(_) => return Vec::new(),
    };
    vec!["acp".to_owned(), name.to_owned()]
}

/// The mode the agent starts in: a planning session is read-only. Both agents read it
/// (`INITIAL_AGENT_MODE`), so the first turn already runs in the right mode. Each agent also
/// gets the flags of `permissions` the ACP client cannot pass, so it starts its CLI under the
/// same reading of the policy as the board judges its requests by: a Claude agent the flags of
/// its execution session (the sandbox settings, or the fallback's allow-list), a Codex agent
/// the network, when the policy opens it for an execution session, and the subagent setting.
pub(super) fn env(request: &LaunchRequest, permissions: &Permissions) -> Vec<(String, String)> {
    let phase = request.claim.phase;
    let mode = match phase {
        SessionPhase::Planning => "read-only",
        SessionPhase::Execution => "workspace-write",
    };
    let mut env = vec![("INITIAL_AGENT_MODE".to_owned(), mode.to_owned())];
    match request.claim.provider {
        Provider::Codex => {
            let flags = permissions.codex_flags(request);
            env.push((CODEX_FLAGS.to_owned(), serde_json::json!(flags).to_string()));
        }
        Provider::ClaudeCode => {
            if let Some(args) = permissions.claude_args() {
                env.push((
                    CLAUDE_LAUNCH.to_owned(),
                    serde_json::json!(args).to_string(),
                ));
            }
        }
        Provider::External(_) => {}
    }
    env
}
