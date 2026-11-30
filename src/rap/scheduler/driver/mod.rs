//! What differs per provider when the board runs a session: the command line, the channel a
//! live session takes messages on, and how the output is read. One `LiveDriver` per way of
//! driving a provider; `select_driver` is the only place that picks one.
//!
//! A driver is stateless. The state of a running session lives in the `Observed` the output
//! follower fills and in the `LiveInput` its channel (a `Dialect`) writes to: the driver
//! opens that channel in `attach`, and from then on the hub sends a message, an interrupt, or
//! a close through it without knowing the provider.

use super::acp;
mod claude;
mod codex;

use std::path::Path;
use std::process::Child;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread::JoinHandle;

use super::live::LiveHub;
use super::output::Observed;
use super::providers::ProviderCommand;
use super::runner::LaunchRequest;
use super::{Provider, SessionPhase};

/// How a launch runs: the board's own planning run of a request, one prompt and out, or a live
/// session whose stdin stays open.
pub(super) enum LaunchMode<'a> {
    /// A live session. The prompt is not an argument: it is the first message on the channel.
    Live,
    /// The usual non-interactive run of `prompt`.
    OneShot { prompt: &'a str },
    /// The planning run of a request, which registers its plan on the board itself.
    RequestPlan { brief: &'a str, data_dir: &'a Path },
}

impl LaunchMode<'_> {
    /// Whether the child keeps its stdin open for messages.
    pub(super) fn is_live(&self) -> bool {
        matches!(self, Self::Live)
    }
}

/// Whether a launch that is not a request plan runs live: only execution sessions, and only
/// when the server keeps a hub.
pub(super) fn runs_live(hub_set: bool, phase: SessionPhase) -> bool {
    hub_set && phase == SessionPhase::Execution
}

/// What a driver needs to open the live session of a child that was just started.
pub(super) struct Attach<'a> {
    pub(super) child: &'a mut Child,
    pub(super) request: &'a LaunchRequest,
    /// The first message.
    pub(super) prompt: &'a str,
    pub(super) hub: &'a LiveHub,
    pub(super) observed: Observed,
    /// Set when the child has exited.
    pub(super) done: Arc<AtomicBool>,
    /// The attempt's output file, which the driver writes when it owns the child's stdout.
    pub(super) log: &'a Path,
}

/// One way of driving a provider's CLI.
pub(super) trait LiveDriver: Send + Sync {
    /// The program and arguments to start for `request` in `mode`. The environment of a launch
    /// is the same for every driver (only the connection secret; see the worker).
    fn command(&self, request: &LaunchRequest, mode: &LaunchMode<'_>) -> ProviderCommand;

    /// Environment variables the child gets besides the connection secret.
    fn env(&self, _request: &LaunchRequest) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Whether the driver reads the child's stdout itself. Then the child's output is a pipe
    /// and the driver writes the attempt's log file; otherwise the child writes that file.
    fn owns_stdout(&self) -> bool {
        false
    }

    /// Open the live channel on the child's stdin, start the session with the prompt, register
    /// the channel in the hub, and start the thread that closes stdin when the turns are over.
    /// Returns that thread, joined when the child has exited; `None` when the session could
    /// not be set up.
    fn attach(&self, attach: Attach<'_>) -> Option<JoinHandle<()>>;

    /// Note the turn events of one output line (a turn started or ended): what the idle
    /// closer waits for.
    fn track_turns(&self, observed: &Observed, line: &str);

    /// The native session or thread id the line reports.
    fn session_id(&self, line: &str) -> Option<String>;

    /// The tools the line reports as denied.
    fn permission_denials(&self, line: &str) -> Vec<String>;

    /// When the line says the provider's usage limit was hit, until when (`fallback_until`
    /// when the line gives no time).
    fn rate_limit_until(&self, line: &str, fallback_until: i64) -> Option<i64>;

    /// Whether the child's exit ended its work cleanly.
    fn exited_clean(&self, live: bool, success: bool, observed: &Observed) -> bool;
}

/// Which driver a provider gets, set by `RAP_DRIVER_<PROVIDER>` (`CLAUDE`, `CODEX`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DriverChoice {
    Default,
    Acp,
}

impl DriverChoice {
    /// The choice for `provider` from its environment variable; anything but `acp` is the
    /// default.
    pub(super) fn of(provider: Provider) -> Self {
        let name = match provider {
            Provider::ClaudeCode => "RAP_DRIVER_CLAUDE",
            Provider::Codex => "RAP_DRIVER_CODEX",
        };
        Self::parse(std::env::var(name).ok().as_deref())
    }

    pub(super) fn parse(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some(v) if v.eq_ignore_ascii_case("acp") => Self::Acp,
            _ => Self::Default,
        }
    }
}

/// The driver for a launch of `provider` in `phase` and `mode`. The one place that chooses.
pub(super) fn select_driver(
    provider: Provider,
    phase: SessionPhase,
    mode: &LaunchMode<'_>,
) -> &'static dyn LiveDriver {
    pick(DriverChoice::of(provider), provider, phase, mode)
}

/// The driver for an explicit `choice`. ACP drives live execution sessions only; every other
/// launch keeps the provider's own driver.
pub(super) fn pick(
    choice: DriverChoice,
    provider: Provider,
    phase: SessionPhase,
    mode: &LaunchMode<'_>,
) -> &'static dyn LiveDriver {
    if choice == DriverChoice::Acp && mode.is_live() && phase == SessionPhase::Execution {
        return acp_driver(provider);
    }
    default_driver(provider)
}

/// The driver that reads the log of an attempt, by the format its first line names: the ACP
/// driver for a log the ACP client wrote, else the provider's own. Choosing the driver by the
/// log, not by the setting, keeps a session saved by one driver readable after the setting
/// changes.
pub(super) fn driver_for_log(
    provider: Provider,
    first_line: Option<&str>,
) -> &'static dyn LiveDriver {
    if first_line.is_some_and(acp::is_marker) {
        acp_driver(provider)
    } else {
        default_driver(provider)
    }
}

fn acp_driver(provider: Provider) -> &'static dyn LiveDriver {
    match provider {
        Provider::ClaudeCode => &acp::CLAUDE,
        Provider::Codex => &acp::CODEX,
    }
}

fn default_driver(provider: Provider) -> &'static dyn LiveDriver {
    match provider {
        Provider::ClaudeCode => &claude::ClaudeDriver,
        Provider::Codex => &codex::CodexDriver,
    }
}

#[cfg(test)]
mod tests;
