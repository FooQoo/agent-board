//! The end of a board-started session: its connection is released and its end recorded.

use super::{CliProviderAdapter, now_secs};
use crate::system::execution::output::Observed;
use crate::system::scheduler::runner::ProviderAdapter;
use crate::system::scheduler::{Claim, StoppedOutcome};
use crate::system::store::SessionPhase;

impl CliProviderAdapter {
    /// Keep the usage the attempt reported, when it changed since it was last kept. The
    /// scheduler probes a running attempt on every pass, so a usage that changes often is kept
    /// at most once a pass.
    pub(super) fn record_usage(&self, claim: &Claim, observed: &Observed) {
        if let Some(store) = &self.store
            && let Some(usage) = observed.changed_usage()
        {
            let _ = store.record_attempt_usage(claim.attempt_id.0, &usage, now_secs());
        }
    }

    pub(super) fn record_end(&self, claim: &Claim, exit_code: Option<i32>, denied: &[String]) {
        self.release_connection(claim);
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
