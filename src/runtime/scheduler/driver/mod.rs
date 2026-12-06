//! What differs per provider when the board runs a session: the command line, the channel a
//! live session takes messages on, and how the output is read. Every launch of every provider
//! runs over ACP: Claude and Codex through our own agents (`agboard acp claude`, `agboard acp codex`),
//! an external provider (Antigravity, or one registered with `agboard provider`) through the
//! command of its registry entry. `select` is the only place that picks the driver.
//!
//! A driver is stateless. The state of a running session lives in the `Observed` the output
//! follower fills and in the `LiveInput` its channel (a `Dialect`) writes to: the driver
//! opens that channel in `attach`, and from then on the hub sends a message, an interrupt, or
//! a close through it without knowing the provider.

use crate::runtime::turn_context::BoardTurn;

use std::path::Path;
use std::process::Child;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread::JoinHandle;

use super::acp::{self, Permissions};
use super::live::LiveHub;
use super::output::Observed;
use super::providers::ProviderCommand;
use super::runner::LaunchRequest;
use super::{Provider, SessionPhase};

/// Whether a launch that is not a request plan runs live: only execution sessions (and every
/// session of an external provider), and only when the server keeps a hub.
pub(super) fn runs_live(hub_set: bool, phase: SessionPhase, provider: Provider) -> bool {
    // An external provider is driven over ACP in every phase.
    hub_set && (phase == SessionPhase::Execution || provider.external().is_some())
}

/// What a driver needs to open the live session of a child that was just started.
pub(super) struct Attach<'a> {
    pub(super) child: &'a mut Child,
    pub(super) request: &'a LaunchRequest,
    /// The first message.
    pub(super) prompt: &'a str,
    /// The first message of a new session that takes the place of the saved one when the adapter
    /// cannot reopen it: the earlier runs' work comes first. `None` when nothing was kept.
    pub(super) new_session_prompt: Option<&'a str>,
    pub(super) hub: &'a LiveHub,
    pub(super) observed: Observed,
    /// Set when the child has exited.
    pub(super) done: Arc<AtomicBool>,
    /// The attempt's output file, which the driver writes: it owns the child's stdout.
    pub(super) log: &'a Path,
    /// The board the session works on, when the client adds its progress table and the usage of
    /// `agboard` to each message itself (a provider with no hook).
    pub(super) board: Option<BoardTurn>,
    /// The language of the lines the board itself writes to the log. What the agent is told
    /// stays in English.
    pub(super) lang: crate::foundation::lang::Lang,
    /// The permission table's inputs, read once when the launch started; `env` got the same.
    pub(super) permissions: &'a Permissions,
}

/// One way of driving a provider over ACP.
pub(super) trait LiveDriver: Send + Sync {
    /// The program and arguments to start for `request`. The environment of a launch is the
    /// same for every driver (only the connection secret; see the worker).
    fn command(&self, request: &LaunchRequest) -> ProviderCommand;

    /// Environment variables the child gets besides the connection secret.
    fn env(&self, _request: &LaunchRequest, _permissions: &Permissions) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Open the live channel on the child's stdin, start the session with the prompt, register
    /// the channel in the hub, and start the thread that closes stdin when the turns are over.
    /// Returns that thread, joined when the child has exited; `None` when the session could
    /// not be set up.
    fn attach(&self, attach: Attach<'_>) -> Option<JoinHandle<()>>;

    /// The native session or thread id the line reports.
    fn session_id(&self, line: &str) -> Option<String>;

    /// Whether the child's exit ended its work cleanly.
    fn exited_clean(&self, live: bool, success: bool, observed: &Observed) -> bool;
}

/// The one place that chooses the driver of a launch: our own agent for Claude and Codex, the
/// registry entry for an external provider.
pub(super) fn select(provider: Provider) -> &'static dyn LiveDriver {
    match provider {
        Provider::ClaudeCode => &acp::CLAUDE,
        Provider::Codex => &acp::CODEX,
        Provider::External(id) => acp::external_driver(id),
    }
}

#[cfg(test)]
mod tests;
