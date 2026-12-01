//! Choosing the driver of one launch.
//!
//! The setting of a provider comes from `RAP_DRIVER_CLAUDE` / `RAP_DRIVER_CODEX`:
//!
//! - unset or empty: the provider's default, `CLAUDE_DEFAULT` / `CODEX_DEFAULT` below
//!   (`legacy` for both);
//! - `legacy` (also `native`, `default`): the provider's own hand-written driver, on the
//!   interface built into its CLI;
//! - `acp-external` (also `acp`, kept as an alias): an external ACP adapter (`codex-acp`,
//!   `claude-agent-acp`), with no fallback;
//! - `auto`: the external adapter when it is found and passes the startup probe, else the
//!   legacy driver for that launch, with the reason in the run log;
//! - `rap`: our own ACP agent (`rap acp <provider>`, the same binary started as a child), see
//!   `acp::own`. It is an opt-in that drives every launch (live, one-shot, and planning);
//!   `legacy` goes back, and a binary that cannot be found falls back to `legacy` for that
//!   launch, with the reason in the run log.
//!
//! Resuming. An ACP session resumes over `session/resume` (or `session/load`) with the id the
//! adapter reported, and both external adapters keep their sessions in the provider's own
//! store, so the id is the provider's own session id. A session saved by the legacy driver
//! resumes on that driver, though: `auto` looks for the attempt log that holds the id and
//! stays on the driver that wrote it. A forced `acp-external` takes the saved id to the
//! adapter as it is.

use std::path::{Path, PathBuf};

use super::acp;
use super::{LaunchMode, LiveDriver, SessionPhase, acp_driver, default_driver, rap_driver};
use crate::rap::scheduler::Provider;

/// What a provider gets when its variable is not set. Both providers use the interface built
/// into their own CLI (Claude's stream-json, Codex's app-server): the owner chose that over an
/// ACP adapter in between until our own adapters have shown parity with it.
pub(super) const CLAUDE_DEFAULT: Setting = Setting::Legacy;
pub(super) const CODEX_DEFAULT: Setting = Setting::Legacy;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Setting {
    Auto,
    AcpExternal,
    Rap,
    Legacy,
}

impl Setting {
    pub(super) fn parse(value: Option<&str>, default: Self) -> Self {
        match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            None | Some("") => default,
            Some("auto") => Self::Auto,
            Some("acp" | "acp-external") => Self::AcpExternal,
            Some("rap") => Self::Rap,
            Some(_) => Self::Legacy,
        }
    }

    pub(super) fn of(provider: Provider) -> Self {
        let (variable, default) = match provider {
            Provider::ClaudeCode => ("RAP_DRIVER_CLAUDE", CLAUDE_DEFAULT),
            Provider::Codex => ("RAP_DRIVER_CODEX", CODEX_DEFAULT),
            // An external provider has no other driver.
            Provider::External(_) => return Self::AcpExternal,
        };
        Self::parse(std::env::var(variable).ok().as_deref(), default)
    }
}

/// The outcome of a choice.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Decision {
    Acp,
    Native,
    /// The provider's own driver, because ACP was the choice and could not be used.
    Fallback(String),
}

/// Decide for a launch that could run over ACP. `adapter` is the located adapter, `probe`
/// checks it, and `saved_by_native` says the session being resumed was saved by the provider's
/// own driver.
pub(super) fn decide(
    setting: Setting,
    adapter: Option<&Path>,
    saved_by_native: bool,
    probe: impl FnOnce(&Path) -> Result<(), String>,
) -> Decision {
    match setting {
        Setting::Legacy | Setting::Rap => Decision::Native,
        Setting::AcpExternal => Decision::Acp,
        Setting::Auto if saved_by_native => {
            Decision::Fallback("the saved session was started by the provider's own driver".into())
        }
        Setting::Auto => match adapter {
            None => Decision::Fallback("the ACP adapter was not found".into()),
            Some(path) => match probe(path) {
                Ok(()) => Decision::Acp,
                Err(reason) => Decision::Fallback(reason),
            },
        },
    }
}

/// The driver of a launch and, when ACP was the choice and was not used, why.
pub(in crate::rap::scheduler) struct Selected {
    pub(in crate::rap::scheduler) driver: &'static dyn LiveDriver,
    pub(in crate::rap::scheduler) fallback: Option<String>,
    /// The driver runs the launch as an ACP session whatever its mode: our own agent runs
    /// one-shot and planning launches that way too, as a session of one prompt.
    pub(in crate::rap::scheduler) session: bool,
}

/// The one place that chooses. Our own agent (`rap`) drives every launch; the external adapters
/// drive live execution sessions only, and every other launch keeps the provider's own driver.
/// `log_dir` and `native_id` find the log of a session that is being resumed.
pub(in crate::rap::scheduler) fn select(
    provider: Provider,
    phase: SessionPhase,
    mode: &LaunchMode<'_>,
    resumed: Option<(&Path, &str)>,
) -> Selected {
    let native = |fallback| Selected {
        driver: default_driver(provider),
        fallback,
        session: false,
    };
    if provider.external().is_some() {
        return Selected {
            driver: acp_driver(provider),
            fallback: None,
            session: false,
        };
    }
    if Setting::of(provider) == Setting::Rap {
        return match acp::own_program() {
            Some(_) => Selected {
                driver: rap_driver(provider),
                fallback: None,
                session: true,
            },
            None => {
                let reason = "the board's own binary was not found, so it cannot start rap acp";
                eprintln!("rap: driver fallback provider={provider:?} because {reason}");
                native(Some(reason.to_owned()))
            }
        };
    }
    if !mode.is_live() || phase != SessionPhase::Execution {
        return native(None);
    }
    let saved_by_native = resumed.is_some_and(|(log_dir, id)| saved_by_native_driver(log_dir, id));
    let decision = decide(
        Setting::of(provider),
        locate(provider).as_deref(),
        saved_by_native,
        acp::probe,
    );
    match decision {
        Decision::Acp => Selected {
            driver: acp_driver(provider),
            fallback: None,
            session: false,
        },
        Decision::Native => native(None),
        Decision::Fallback(reason) => {
            eprintln!("rap: driver fallback provider={provider:?} because {reason}");
            native(Some(reason))
        }
    }
}

/// The adapter of `provider`: the path in its variable, else its name on `PATH`, else the
/// `adapters` folder of the data area. `None` when none exists; a path named by the variable
/// is returned as given, so a wrong one fails the probe with its own name.
pub(in crate::rap::scheduler) fn locate(provider: Provider) -> Option<PathBuf> {
    let (variable, name) = match provider {
        Provider::Codex => ("RAP_ACP_CODEX_PATH", "codex-acp"),
        Provider::ClaudeCode => ("RAP_ACP_CLAUDE_PATH", "claude-agent-acp"),
        // The command of an external provider is in the registry.
        Provider::External(_) => return None,
    };
    if let Some(path) = std::env::var_os(variable).filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(path));
    }
    let on_path = std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|dir| dir.join(name))
            .find(|candidate| candidate.is_file())
    });
    on_path.or_else(|| {
        let shared = crate::paths::data_dir().ok()?.join("adapters").join(name);
        shared.is_file().then_some(shared)
    })
}

/// Whether the newest attempt log that mentions `id` was written by the provider's own driver
/// (it has no ACP marker on its first line). A log that cannot be found says nothing.
fn saved_by_native_driver(log_dir: &Path, id: &str) -> bool {
    use std::io::{BufRead, BufReader};
    let Ok(entries) = std::fs::read_dir(log_dir) else {
        return false;
    };
    let mut logs: Vec<_> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "jsonl"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    logs.sort_by_key(|log| std::cmp::Reverse(log.0));
    for (_, path) in logs.into_iter().take(200) {
        let Ok(file) = std::fs::File::open(&path) else {
            continue;
        };
        let lines: Vec<String> = BufReader::new(file)
            .lines()
            .map_while(Result::ok)
            .take(40)
            .collect();
        if lines.iter().any(|line| line.contains(id)) {
            return !lines.first().is_some_and(|first| acp::is_marker(first));
        }
    }
    false
}

#[cfg(test)]
mod rap_tests;
#[cfg(test)]
mod tests;
