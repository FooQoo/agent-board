//! The end of a board-started session: its connection is revoked and its end recorded.

use super::{CliProviderAdapter, now_secs};
use crate::runtime::SessionPhase;
use crate::runtime::scheduler::{Claim, StoppedOutcome};

impl CliProviderAdapter {
    pub(super) fn close_connection(&self, claim: &Claim) {
        if let Some(sessions) = &self.sessions {
            sessions.close(claim);
        }
    }

    pub(super) fn record_end(&self, claim: &Claim, exit_code: Option<i32>, denied: &[String]) {
        self.close_connection(claim);
        if let Some(store) = &self.store {
            let _ = store.record_board_run_end(claim.work_id, now_secs(), exit_code, denied);
        }
    }

    /// How a child that exited ends its attempt, and the plan it leaves (`output`, for a
    /// planning session of a card).
    pub(super) fn stopped_outcome(
        &self,
        claim: &Claim,
        clean: bool,
        rate_limit: Option<i64>,
        auth_required: bool,
        output: String,
    ) -> (StoppedOutcome, Option<Vec<u8>>) {
        if self.stop_requested(claim) {
            (StoppedOutcome::Canceled, None)
        } else if let Some(until) = rate_limit {
            (StoppedOutcome::RateLimited { until }, None)
        } else if !clean && auth_required {
            (StoppedOutcome::AuthRequired, None)
        } else if !clean {
            (StoppedOutcome::Retry { now: now_secs() }, None)
        } else if self.request_plan_brief(claim).is_some() {
            (StoppedOutcome::Planned, None)
        } else if claim.phase == SessionPhase::Planning {
            (StoppedOutcome::PlanReady, Some(output.into_bytes()))
        } else {
            (StoppedOutcome::Verify, None)
        }
    }
}
