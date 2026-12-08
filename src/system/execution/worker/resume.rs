//! A resumed attempt whose saved session could not be opened.

use super::{CliProviderAdapter, now_secs};
use crate::system::execution::output::Observed;
use crate::system::scheduler::Claim;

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
                "The saved session could not be resumed, so the next attempt starts a new session with what the earlier runs did.",
                "保存されたセッションを再開できなかったため、次の試行は、前回までの作業を含めて、新しいセッションで始めます。",
            );
        }
        None
    }

    /// The first message of an attempt whose own message is `base` (the brief of a request's
    /// planning run, or of a card's run), and the one for a new session that replaces the saved
    /// one: in both, the earlier runs' work goes before `base` when the board kept it.
    pub(super) fn first_prompts(&self, claim: &Claim, base: String) -> (String, Option<String>) {
        let prompt = self.with_resume_fallback(claim, base);
        let new_session = self.new_session_prompt(claim, &prompt);
        (prompt, new_session)
    }

    /// The first message for the case that the saved session is not really reopened: the ACP
    /// client then opens a new session without a word (an adapter with no resume support), so the
    /// earlier runs' work, kept when the run started, goes before the message. `None` when the
    /// attempt has no saved session or nothing was kept.
    pub(super) fn new_session_prompt(&self, claim: &Claim, prompt: &str) -> Option<String> {
        claim.native_id.as_ref()?;
        let kept = self
            .store
            .as_ref()?
            .saved_resume_fallback(claim.work_id)
            .ok()??;
        Some(format!("{}\n\n{prompt}", kept.trim_end()))
    }

    /// The first message of an attempt that opens a new session because resuming the saved one
    /// failed: what the earlier runs did comes before the run's own message, when the board
    /// kept it when it started the run.
    pub(super) fn with_resume_fallback(&self, claim: &Claim, prompt: String) -> String {
        if claim.native_id.is_some() {
            return prompt;
        }
        let kept = self
            .store
            .as_ref()
            .and_then(|store| store.resume_fallback(claim.work_id).ok().flatten());
        match kept {
            Some(text) => format!("{}\n\n{prompt}", text.trim_end()),
            None => prompt,
        }
    }
}
