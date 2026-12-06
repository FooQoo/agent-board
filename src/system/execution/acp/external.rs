//! What differs for an external provider (one registered in `providers.json`): the command,
//! its arguments and environment come from the registry, and every launch of it runs over
//! ACP, planning included. The board knows nothing else about such a provider.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use super::AcpDriver;
use crate::system::execution::providers::ProviderCommand;
use crate::system::providers::{self, ExternalProvider};
use crate::system::scheduler::runner::LaunchRequest;
use crate::system::scheduler::{ExternalId, Provider};
use crate::system::worktree::sandbox::git_writable_roots;

/// The driver of an external provider. One is made per id and kept: a driver is a plain value
/// that reads the registry when it is used, so a change of the file needs no new one.
pub(in crate::system::execution) fn driver(id: ExternalId) -> &'static AcpDriver {
    static DRIVERS: OnceLock<Mutex<HashMap<&'static str, &'static AcpDriver>>> = OnceLock::new();
    let mut drivers = DRIVERS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    drivers.entry(id.slug()).or_insert_with(|| {
        Box::leak(Box::new(AcpDriver {
            provider: Provider::External(id),
        }))
    })
}

/// The registry entry of `provider` when it is an external one that is registered.
pub(in crate::system::execution) fn registered(provider: Provider) -> Option<ExternalProvider> {
    providers::find_here(provider.external()?.slug())
}

/// Why `request` cannot start, when the registry does not allow it: the provider was
/// removed, or it does not take planning runs.
pub(in crate::system::execution) fn refusal(request: &LaunchRequest) -> Option<String> {
    let id = request.claim.provider.external()?;
    let Some(provider) = providers::find_here(id.slug()) else {
        return Some(format!(
            "the external provider \"{}\" is not registered in providers.json",
            id.slug()
        ));
    };
    (!provider.planning && request.claim.phase == crate::system::store::SessionPhase::Planning)
        .then(|| {
            format!(
                "the external provider \"{}\" is set not to take planning runs (planning: false)",
                id.slug()
            )
        })
}

/// The command to start: the registered one with its arguments and the extra arguments of
/// `cwdArg` for this workspace.
pub(super) fn command(provider: Provider, request: &LaunchRequest) -> ProviderCommand {
    let Some(entry) = registered(provider) else {
        return ProviderCommand {
            program: provider
                .external()
                .map_or_else(String::new, |id| id.slug().to_owned()),
            args: Vec::new(),
        };
    };
    let workspace = &request.claim.workspace;
    let mut args = entry.args.clone();
    args.extend(entry.extra_args(workspace, &git_writable_roots(workspace)));
    ProviderCommand {
        program: entry.command,
        args,
    }
}

/// The variables of the registry entry.
pub(super) fn env(provider: Provider) -> Vec<(String, String)> {
    registered(provider)
        .map(|entry| entry.env.into_iter().collect())
        .unwrap_or_default()
}

/// What the client needs of an external provider's registry entry, and the warnings to put in
/// the run log first, in `lang`: how to reopen a session, and whether a note for a running turn waits for
/// the next one. A built-in provider keeps the defaults of its adapter.
pub(super) fn attach_settings(
    provider: Provider,
    log: &std::path::Path,
    lang: crate::foundation::lang::Lang,
) -> (providers::ResumeMode, bool) {
    let Some(entry) = registered(provider) else {
        return (providers::ResumeMode::Advertised, false);
    };
    let flagged = providers::auto_approve_args(&entry);
    if !flagged.is_empty() {
        let message = providers::auto_approve_message_in(&entry.label, &flagged, lang);
        super::transport::notice(log, "warning", &message);
    }
    (entry.resume, true)
}
