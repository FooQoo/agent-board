//! Our own ACP agents as the adapter of a launch: `RAP_DRIVER_CLAUDE=rap` and
//! `RAP_DRIVER_CODEX=rap`. The adapter is the board's own binary started again as
//! `rap acp codex` or `rap acp claude` (see `acp_agent`), so there is nothing to install and
//! no Node: the child speaks the provider's own CLI interface to the CLI and ACP to the
//! board's client, which is the client of every ACP launch.
//!
//! This is stage 1 of the move to our own agents: an opt-in. Nothing is selected by default
//! (an unset variable is `legacy`, the hand-written driver on the CLI's own interface), and
//! `RAP_DRIVER_<PROVIDER>=legacy` goes back at any time; the next launch of a card uses it.
//! Where the board cannot find its own binary the launch falls back to `legacy` and the run
//! log says why (see `driver::select`). Later stages (the default, then the removal of the
//! legacy drivers) wait for a release of opt-in use.

use std::path::PathBuf;

use crate::rap::acp_agent::CODEX_FLAGS;
use crate::rap::scheduler::runner::LaunchRequest;
use crate::rap::scheduler::{Provider, SessionPhase, codex_network, subagents};

/// The binary to start as the agent: the path in `RAP_ACP_SELF` (for tests and for a binary
/// that was moved), else the running binary. `None` when it cannot be found.
pub(in crate::rap::scheduler) fn program() -> Option<PathBuf> {
    match std::env::var_os("RAP_ACP_SELF").filter(|p| !p.is_empty()) {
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
/// (`INITIAL_AGENT_MODE`), so the first turn already runs in the right mode. A Codex agent
/// also gets the flags the hand-written driver passed that the ACP client cannot: the network,
/// when the policy opens it for an execution session, and the subagent setting.
pub(super) fn env(request: &LaunchRequest) -> Vec<(String, String)> {
    let phase = request.claim.phase;
    let mode = match phase {
        SessionPhase::Planning => "read-only",
        SessionPhase::Execution => "workspace-write",
    };
    let mut env = vec![("INITIAL_AGENT_MODE".to_owned(), mode.to_owned())];
    if request.claim.provider == Provider::Codex {
        let mut flags = codex_network::exec_flags(phase);
        flags.extend(subagents::codex_flags(request));
        env.push((CODEX_FLAGS.to_owned(), serde_json::json!(flags).to_string()));
    }
    env
}
