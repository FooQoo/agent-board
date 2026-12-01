//! The end of a board-started session: its connection is revoked and its end recorded.

use super::{CliProviderAdapter, now_secs};
use crate::rap::scheduler::Claim;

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
}
