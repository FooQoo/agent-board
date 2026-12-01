//! A resumed attempt whose saved session could not be opened.

use super::{CliProviderAdapter, now_secs};
use crate::rap::scheduler::Claim;
use crate::rap::scheduler::output::Observed;

impl CliProviderAdapter {
    /// The session id to keep for an attempt that just ended. An attempt that resumed a saved
    /// session and failed before the provider reported any session could not open the saved
    /// one: its id is forgotten, so the retry of this attempt and the card's next run open a
    /// new session, and the card's history says so. A run a person stopped, or one that hit a
    /// rate limit, keeps its id.
    pub(super) fn id_after_end(
        &self,
        claim: &Claim,
        clean: bool,
        observed: &Observed,
        native_id: Option<String>,
    ) -> Option<String> {
        // A rate limit is a wait, not a session that cannot be opened.
        let failed = claim.native_id.is_some()
            && !clean
            && !observed.native_id_reported()
            && observed.rate_limit().is_none()
            // Not signed in is no fault of the session: its id stays.
            && !observed.auth_required.load(std::sync::atomic::Ordering::SeqCst);
        if !failed || self.stop_requested(claim) {
            return native_id;
        }
        if let Some(store) = &self.store {
            let _ = store.record_resume_failure(claim.work_id, claim.session_id, now_secs());
        }
        if let Some(sessions) = &self.sessions {
            sessions.note_on_card(
                claim,
                "The saved session could not be resumed, so the next attempt starts a new session.",
                "保存されたセッションを再開できなかったため、次の試行は新しいセッションで始めます。",
            );
        }
        None
    }
}
