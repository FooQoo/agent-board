//! What the board knows about a run besides its process: the request it plans for, and whether
//! a person asked to stop it.

use super::CliProviderAdapter;
use crate::rap::SessionPhase;
use crate::rap::scheduler::Claim;

impl CliProviderAdapter {
    /// The first instruction of the work item's planning run when it is the planning run of a
    /// request, which registers its plan on the board and has no plan to approve.
    pub(super) fn request_plan_brief(&self, claim: &Claim) -> Option<String> {
        if claim.phase != SessionPhase::Planning {
            return None;
        }
        self.store
            .as_ref()?
            .request_plan_brief(claim.work_id)
            .ok()
            .flatten()
    }

    /// Whether a person asked to stop this run: its end is then final, never a retry.
    pub(super) fn stop_requested(&self, claim: &Claim) -> bool {
        self.store.as_ref().is_some_and(|store| {
            store
                .board_run_stop_requested(claim.work_id)
                .unwrap_or(false)
        })
    }
}

/// The time now, in seconds since the epoch.
pub(in crate::rap::scheduler) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}
