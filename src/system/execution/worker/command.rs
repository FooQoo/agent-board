//! The command a child is started with: the planning run of a request, a live session, or
//! the one-shot run of a card. Every one of them is an ACP session of the provider's driver.

use super::CliProviderAdapter;
use crate::system::execution::acp::AcpDriver;
use crate::system::execution::acp::Permissions;
use crate::system::execution::driver::{runs_live, select};
use crate::system::execution::providers::ProviderCommand;
use crate::system::scheduler::LaunchRequest;
use crate::system::store::SessionPhase;

/// How a child is started: its command, whether it is registered as a live session of the
/// server, and the driver that reads its output and opens its channel.
pub(super) struct Launch {
    pub(super) command: ProviderCommand,
    /// The session takes notes from the server's hub. Any other session registers in a hub of
    /// its own, so a note is not delivered into it.
    pub(super) live: bool,
    pub(super) env: Vec<(String, String)>,
    pub(super) driver: &'static AcpDriver,
    /// The first message, when it is not the one the caller made: the brief of a request's
    /// planning run.
    pub(super) prompt: Option<String>,
    /// The permission table's inputs, read once for the launch: the child's flags (`env`) and
    /// the verdicts on its requests both come from them.
    pub(super) permissions: Permissions,
}

/// The first message of a session started for `request`, before the resume fallback: a plan
/// request for a planning session, the brief for an execution session.
pub(super) fn base_prompt(request: &LaunchRequest) -> String {
    match request.claim.phase {
        SessionPhase::Planning => {
            "Create a concise implementation plan for this task. Do not modify files.".to_owned()
        }
        SessionPhase::Execution => request
            .contract_document
            .as_deref()
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
            .unwrap_or_else(|| "Execute the approved task.".to_owned()),
    }
}

impl CliProviderAdapter {
    /// What to start for `request`. The plan run of a request is never live, unless its
    /// provider is an external one.
    pub(super) fn launch(&self, request: &LaunchRequest) -> Launch {
        let claim = &request.claim;
        let brief = self.request_plan_prompt(claim);
        let external = claim.provider.external().is_some();
        let live = match (&brief, &self.data_dir) {
            (Some(_), _) if external && self.hub.is_some() => true,
            (Some(_), Some(_)) => false,
            _ => runs_live(self.hub.is_some(), claim.phase, claim.provider),
        };
        let driver = select(claim.provider);
        // The policy file of the data directory that holds the board's files, the same one the
        // server reads (see `server::api::run_publish`).
        let data_dir = self
            .data_dir
            .as_deref()
            .map(crate::system::mode::data_dir_of);
        let permissions = Permissions::of(request, data_dir.as_deref());
        Launch {
            command: driver.command(request),
            live,
            env: driver.env(request, &permissions),
            driver,
            prompt: brief,
            permissions,
        }
    }
}
