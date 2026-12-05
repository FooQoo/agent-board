//! What the client does with an error that ends a session: say why in the run log, and tell
//! the scheduler whether trying again can help. A provider that wants the user to sign in is
//! not retried: the board never signs in for the user, and no retry changes that.

use std::path::Path;
use std::sync::atomic::Ordering;

use agent_client_protocol::ErrorCode;

use super::transport::notice;
use crate::foundation::lang::Lang;
use crate::runtime::scheduler::output::Observed;

/// What the log says when a provider asks for authentication, in English and in Japanese.
const SIGN_IN: (&str, &str) = (
    "The provider needs you to sign in first (authentication required). Sign in with that provider's own CLI yourself, then run the card again. The board never signs in for you and does not retry.",
    "プロバイダーへのサインインが必要です(認証が必要)。そのプロバイダー自身の CLI で利用者がサインインしてから、カードをもう一度実行してください。ボードが代わりにサインインすることはなく、再試行もしません。",
);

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
    lang: Lang,
) {
    if !cancelled {
        record(error, observed, log, lang);
    }
}

/// Record the error that ended the session: in the log, and on `observed` so that the run is
/// a failure (and, for authentication, one that is not retried). The provider's own message
/// keeps its text; the board's sentence about signing in is in `lang`.
pub(super) fn record(
    error: &agent_client_protocol::Error,
    observed: &Observed,
    log: &Path,
    lang: Lang,
) {
    observed.client_failed.store(true, Ordering::SeqCst);
    if is_auth_required(error) {
        observed.auth_required.store(true, Ordering::SeqCst);
        notice(log, "error", lang.pick(SIGN_IN.0, SIGN_IN.1));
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
        record_turn_error(&error, true, &observed, &log, Lang::En);
        assert!(!observed.client_failed.load(Ordering::SeqCst));
        assert!(!log.exists());
        assert_eq!(observed.recorded_exit(Some(0)), Some(0));
        record_turn_error(&error, false, &observed, &log, Lang::En);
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
            Lang::En,
        );
        assert!(observed.client_failed.load(Ordering::SeqCst));
        assert!(!observed.auth_required.load(Ordering::SeqCst));
        let observed = Observed::default();
        record(
            &agent_client_protocol::Error::auth_required(),
            &observed,
            &log,
            Lang::En,
        );
        assert!(observed.auth_required.load(Ordering::SeqCst));
        let text = std::fs::read_to_string(&log).unwrap();
        assert!(text.contains("sign in"), "{text}");
        assert!(text.contains(r#""level":"error""#), "{text}");
    }

    #[test]
    fn a_japanese_board_asks_for_sign_in_in_japanese_and_keeps_the_provider_message() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("attempt.jsonl");
        record(
            &agent_client_protocol::Error::auth_required(),
            &Observed::default(),
            &log,
            Lang::Ja,
        );
        record(
            &agent_client_protocol::Error::internal_error(),
            &Observed::default(),
            &log,
            Lang::Ja,
        );
        let text = std::fs::read_to_string(&log).unwrap();
        assert!(
            text.contains("プロバイダーへのサインインが必要です"),
            "{text}"
        );
        assert!(!text.contains("sign in"), "{text}");
        assert!(text.contains("Internal error"), "{text}");
    }
}
