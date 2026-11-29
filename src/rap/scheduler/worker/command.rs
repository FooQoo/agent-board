//! The command a child is started with: the plan run of a request, a live session, or the
//! usual one-shot run.

use super::CliProviderAdapter;
use crate::rap::scheduler::live::{self, Kind};
use crate::rap::scheduler::providers::{ProviderCommand, build_provider_command};
use crate::rap::scheduler::{LaunchRequest, build_request_plan_command};

impl CliProviderAdapter {
    /// The command to start for `request`, and the protocol it speaks when it runs live. The
    /// plan run of a request is never live.
    pub(super) fn launch_command(
        &self,
        request: &LaunchRequest,
        prompt: &str,
    ) -> (ProviderCommand, Option<Kind>) {
        if let (Some(brief), Some(data_dir)) =
            (self.request_plan_brief(&request.claim), &self.data_dir)
        {
            let cmd = build_request_plan_command(
                request.claim.provider,
                request.claim.native_id.as_deref(),
                &request.claim.workspace,
                data_dir,
                &brief,
            );
            return (cmd, None);
        }
        let kind = live::kind_of(
            self.hub.is_some(),
            request.claim.provider,
            request.claim.phase,
        );
        match kind {
            Some(kind) => (live::command_of(kind, request), Some(kind)),
            None => (build_provider_command(request, prompt), None),
        }
    }
}
