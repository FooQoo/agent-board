//! What the client does with an error that ends a session: say why in the run log, and tell
//! the scheduler whether trying again can help. A provider that wants the user to sign in is
//! not retried: the board never signs in for the user, and no retry changes that.

use std::path::Path;
use std::sync::atomic::Ordering;

use agent_client_protocol::ErrorCode;

use super::transport::notice;
use crate::runtime::scheduler::output::Observed;

/// What the log says when a provider asks for authentication.
const SIGN_IN: &str = "The provider needs you to sign in first (authentication required). Sign in with that provider's own CLI yourself, then run the card again. The board never signs in for you and does not retry.";

/// Whether the error is the provider asking for authentication (`-32000`).
pub(super) fn is_auth_required(error: &agent_client_protocol::Error) -> bool {
    error.code == ErrorCode::AUTH_REQUIRED
}

/// Record the error that ended a turn. A turn the board cut off (it sent `session/cancel` and
/// closes the input right after) fails on the adapter side; that is the stop, not a failure, so
/// nothing is logged and the run is not marked failed.
pub(super) fn record_turn_error(
    error: &agent_client_protocol::Error,
    cancelled: bool,
    observed: &Observed,
    log: &Path,
) {
    if !cancelled {
        record(error, observed, log);
    }
}

/// Record the error that ended the session: in the log, and on `observed` so that the run is
/// a failure (and, for authentication, one that is not retried).
pub(super) fn record(error: &agent_client_protocol::Error, observed: &Observed, log: &Path) {
    observed.client_failed.store(true, Ordering::SeqCst);
    if is_auth_required(error) {
        observed.auth_required.store(true, Ordering::SeqCst);
        notice(log, "error", SIGN_IN);
    } else {
        notice(log, "error", &error.message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_cut_off_by_a_cancel_is_not_a_failure() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("attempt.jsonl");
        let observed = Observed::default();
        let error = agent_client_protocol::Error::internal_error();
        record_turn_error(&error, true, &observed, &log);
        assert!(!observed.client_failed.load(Ordering::SeqCst));
        assert!(!log.exists());
        assert_eq!(observed.recorded_exit(Some(0)), Some(0));
        record_turn_error(&error, false, &observed, &log);
        assert!(observed.client_failed.load(Ordering::SeqCst));
        assert_eq!(observed.recorded_exit(Some(0)), Some(1));
        assert!(
            std::fs::read_to_string(&log)
                .unwrap()
                .contains("Internal error")
        );
    }

    #[test]
    fn only_an_authentication_error_is_told_not_to_retry() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("attempt.jsonl");
        let observed = Observed::default();
        record(
            &agent_client_protocol::Error::internal_error(),
            &observed,
            &log,
        );
        assert!(observed.client_failed.load(Ordering::SeqCst));
        assert!(!observed.auth_required.load(Ordering::SeqCst));
        let observed = Observed::default();
        record(
            &agent_client_protocol::Error::auth_required(),
            &observed,
            &log,
        );
        assert!(observed.auth_required.load(Ordering::SeqCst));
        let text = std::fs::read_to_string(&log).unwrap();
        assert!(text.contains("sign in"), "{text}");
        assert!(text.contains(r#""level":"error""#), "{text}");
    }
}
