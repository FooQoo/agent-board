//! The command a child is started with: the planning run of a request, a live session, or
//! the one-shot run of a card. Every one of them is an ACP session of the provider's driver.

use super::CliProviderAdapter;
use crate::runtime::scheduler::LaunchRequest;
use crate::runtime::scheduler::driver::{LiveDriver, runs_live, select};
use crate::runtime::scheduler::providers::ProviderCommand;

/// How a child is started: its command, whether it is registered as a live session of the
/// server, and the driver that reads its output and opens its channel.
pub(super) struct Launch {
    pub(super) command: ProviderCommand,
    /// The session takes notes from the server's hub. Any other session registers in a hub of
    /// its own, so a note is not delivered into it.
    pub(super) live: bool,
    pub(super) env: Vec<(String, String)>,
    pub(super) driver: &'static dyn LiveDriver,
    /// The first message, when it is not the one the caller made: the brief of a request's
    /// planning run.
    pub(super) prompt: Option<String>,
}

impl CliProviderAdapter {
    /// What to start for `request`. The plan run of a request is never live, unless its
    /// provider is an external one.
    pub(super) fn launch(&self, request: &LaunchRequest) -> Launch {
        let claim = &request.claim;
        let brief = self.request_plan_brief(claim);
        let external = claim.provider.external().is_some();
        let live = match (&brief, &self.data_dir) {
            (Some(_), _) if external && self.hub.is_some() => true,
            (Some(_), Some(_)) => false,
            _ => runs_live(self.hub.is_some(), claim.phase, claim.provider),
        };
        let driver = select(claim.provider);
        Launch {
            command: driver.command(request),
            live,
            env: driver.env(request),
            driver,
            prompt: brief,
        }
    }
}
