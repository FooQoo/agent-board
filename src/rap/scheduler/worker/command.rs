//! The command a child is started with: the plan run of a request, a live session, or the
//! usual one-shot run.

use super::CliProviderAdapter;
use crate::rap::scheduler::LaunchRequest;
use crate::rap::scheduler::driver::{LaunchMode, LiveDriver, runs_live, select_driver};
use crate::rap::scheduler::providers::ProviderCommand;

/// How a child is started: its command, whether it keeps stdin open for messages, and the
/// driver that reads its output and opens its live channel.
pub(super) struct Launch {
    pub(super) command: ProviderCommand,
    pub(super) live: bool,
    pub(super) env: Vec<(String, String)>,
    pub(super) driver: &'static dyn LiveDriver,
}

impl CliProviderAdapter {
    /// What to start for `request`. The plan run of a request is never live.
    pub(super) fn launch(&self, request: &LaunchRequest, prompt: &str) -> Launch {
        let claim = &request.claim;
        let brief = self.request_plan_brief(claim);
        let mode = match (&brief, &self.data_dir) {
            (Some(brief), Some(data_dir)) => LaunchMode::RequestPlan { brief, data_dir },
            _ if runs_live(self.hub.is_some(), claim.phase) => LaunchMode::Live,
            _ => LaunchMode::OneShot { prompt },
        };
        let driver = select_driver(claim.provider, claim.phase, &mode);
        Launch {
            command: driver.command(request, &mode),
            live: mode.is_live(),
            env: driver.env(request),
            driver,
        }
    }
}
