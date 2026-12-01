//! The bounds of automatic recovery, as pure rules.
//!
//! A stopped run is retried by its own agent a few times, and only a usage limit or a missing
//! sign-in hands it to another agent. Each kind of stop has its own count; a count is forgotten
//! when the card makes progress and when it is old. Between two attempts the board waits, longer
//! each time, so a run that fails at once is not started again in a loop.

use crate::domain::RunReason;

/// How long an attempt counts: the ledger forgets rows older than this.
pub(super) const WINDOW_SECS: i64 = 6 * 3600;
/// How many automatic recoveries of one owner are allowed in [`CAP_WINDOW_SECS`], whatever
/// progress it makes in between.
pub(super) const CAP_PER_DAY: u32 = 8;
pub(super) const CAP_WINDOW_SECS: i64 = 24 * 3600;
/// How old a stop may be and still be recovered, in minutes, unless `AGBOARD_RECOVERY_WINDOW_MINUTES`
/// says otherwise.
const DEFAULT_MAX_AGE_MINUTES: i64 = 120;
pub(super) const MAX_AGE_VAR: &str = crate::env_name!("RECOVERY_WINDOW_MINUTES");
/// The wait before a hand-over to another agent, in seconds, unless
/// `AGBOARD_RECOVERY_SWITCH_DELAY_SECS` says otherwise.
const DEFAULT_SWITCH_DELAY_SECS: i64 = 30;
pub(super) const SWITCH_DELAY_VAR: &str = crate::env_name!("RECOVERY_SWITCH_DELAY_SECS");
/// `0`, `off`, or `false` here turns the automatic recovery off, whatever the policy file says.
pub(super) const SWITCH_VAR: &str = crate::env_name!("AUTO_RECOVERY");

/// How many times a card may be handed to another agent before progress is made.
pub(super) const MAX_SWITCHES: u32 = 2;
/// The wait before the first retry, in seconds; each retry waits twice as long as the one
/// before, up to [`MAX_DELAY_FACTOR`] times this.
const BASE_DELAY_SECS: i64 = 30;
const MAX_DELAY_FACTOR: i64 = 8;
/// The environment variable that sets the wait before the first retry, in seconds.
pub(super) const DELAY_VAR: &str = crate::env_name!("RECOVERY_DELAY_SECS");

/// The wait before the first retry: `AGBOARD_RECOVERY_DELAY_SECS`, or 30 seconds.
pub(super) fn base_delay() -> i64 {
    std::env::var(DELAY_VAR)
        .ok()
        .and_then(|value| value.trim().parse::<i64>().ok())
        .filter(|secs| *secs >= 0)
        .unwrap_or(BASE_DELAY_SECS)
}

fn number(var: &str) -> Option<i64> {
    std::env::var(var)
        .ok()
        .and_then(|value| value.trim().parse::<i64>().ok())
        .filter(|value| *value >= 0)
}

/// How old a stop may be, in seconds, and still be recovered.
pub(super) fn max_age() -> i64 {
    number(MAX_AGE_VAR)
        .unwrap_or(DEFAULT_MAX_AGE_MINUTES)
        .saturating_mul(60)
}

/// The wait before a hand-over, in seconds.
pub(super) fn switch_delay() -> i64 {
    number(SWITCH_DELAY_VAR).unwrap_or(DEFAULT_SWITCH_DELAY_SECS)
}

/// Whether the automatic recovery is on: the policy file's `autoRecovery` (on by default), unless
/// the environment turns it off.
pub(super) fn enabled(policy_flag: bool) -> bool {
    let off = std::env::var(SWITCH_VAR)
        .map(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "0" | "off" | "false"
            )
        })
        .unwrap_or(false);
    policy_flag && !off
}

/// Whether a stop is one the board may recover: it happened while this server ran (`boot`), and,
/// but for a run that records nothing (which is only known to be stalled by waiting), it is not
/// older than `max_age`. A stop with no known time is left alone.
pub(super) fn fresh(
    reason: RunReason,
    since: Option<i64>,
    boot: i64,
    now: i64,
    max_age: i64,
) -> bool {
    let Some(since) = since else {
        return false;
    };
    if since < boot {
        return false;
    }
    reason == RunReason::Stalled || now - since <= max_age
}

/// How many automatic retries a kind of stop gets; `None` for a stop that is not retried.
pub(super) fn retry_limit(reason: RunReason) -> Option<u32> {
    match reason {
        RunReason::Failed => Some(3),
        RunReason::Stalled => Some(2),
        RunReason::Denied | RunReason::EndedUnmet => Some(1),
        _ => None,
    }
}

/// What to do about a stop that the same agent retries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Retry {
    /// Not a stop that is retried.
    Not,
    /// The wait since the stop is not over yet.
    Wait,
    /// Retry now: this is attempt `attempt` of at most `limit`.
    Go { attempt: u32, limit: u32 },
    /// The attempts are used up: a person decides next.
    Exhausted,
}

/// Decides a retry of `reason` after `done` attempts, when it stopped at `since` (Unix seconds).
pub(super) fn retry(reason: RunReason, done: u32, since: i64, now: i64, base: i64) -> Retry {
    let Some(limit) = retry_limit(reason) else {
        return Retry::Not;
    };
    if done >= limit {
        return Retry::Exhausted;
    }
    let factor = (1_i64 << done.min(6)).min(MAX_DELAY_FACTOR);
    if now - since < base.saturating_mul(factor) {
        return Retry::Wait;
    }
    Retry::Go {
        attempt: done + 1,
        limit,
    }
}

/// What to do about a usage limit or a missing sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Switch {
    /// Not a stop that changes the agent.
    Not,
    /// No other agent can run the card now.
    NoTarget,
    /// The card was handed over as often as it may be before progress is made.
    Exhausted,
    /// Hand the card to this agent.
    Go(String),
}

/// Decides a hand-over of `reason` after `done` hand-overs, to the first of `targets` (agents in
/// ID order that can take the card).
pub(super) fn switch(reason: RunReason, done: u32, targets: &[String]) -> Switch {
    if !matches!(reason, RunReason::RateLimited | RunReason::AuthRequired) {
        return Switch::Not;
    }
    if done >= MAX_SWITCHES {
        return Switch::Exhausted;
    }
    match targets.first() {
        Some(agent) => Switch::Go(agent.clone()),
        None => Switch::NoTarget,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_counts_are_the_ones_of_each_kind_of_stop() {
        assert_eq!(retry_limit(RunReason::Failed), Some(3));
        assert_eq!(retry_limit(RunReason::Stalled), Some(2));
        assert_eq!(retry_limit(RunReason::Denied), Some(1));
        assert_eq!(retry_limit(RunReason::EndedUnmet), Some(1));
        for reason in [
            RunReason::RateLimited,
            RunReason::AuthRequired,
            RunReason::StoppedByPerson,
            RunReason::AwaitingAnswer,
            RunReason::RetryWait,
            RunReason::Queued,
        ] {
            assert_eq!(retry_limit(reason), None, "{reason:?}");
        }
    }

    #[test]
    fn a_retry_waits_longer_each_time_and_stops_at_its_count() {
        let base = 30;
        let go = |done, since, now| retry(RunReason::Failed, done, since, now, base);
        assert_eq!(go(0, 100, 120), Retry::Wait);
        assert_eq!(
            go(0, 100, 130),
            Retry::Go {
                attempt: 1,
                limit: 3
            }
        );
        assert_eq!(go(1, 100, 150), Retry::Wait);
        assert_eq!(
            go(1, 100, 160),
            Retry::Go {
                attempt: 2,
                limit: 3
            }
        );
        assert_eq!(go(2, 100, 200), Retry::Wait);
        assert_eq!(
            go(2, 100, 220),
            Retry::Go {
                attempt: 3,
                limit: 3
            }
        );
        assert_eq!(go(3, 100, 10_000), Retry::Exhausted);
        assert_eq!(
            retry(RunReason::RateLimited, 0, 0, 10_000, base),
            Retry::Not
        );
    }

    #[test]
    fn only_a_stop_made_while_the_server_runs_and_not_too_old_is_recovered() {
        let (boot, now, age) = (1_000, 5_000, 7_200);
        let fresh = |reason, since| fresh(reason, since, boot, now, age);
        assert!(fresh(RunReason::Failed, Some(4_000)));
        assert!(
            !fresh(RunReason::Failed, Some(999)),
            "before the server started"
        );
        assert!(!fresh(RunReason::Failed, None));
        let (boot, now) = (0, 100_000);
        assert!(
            !super::fresh(RunReason::Failed, Some(1), boot, now, age),
            "older than the window"
        );
        assert!(
            super::fresh(RunReason::Stalled, Some(1), boot, now, age),
            "a stall is only known after the wait"
        );
    }

    #[test]
    fn the_switch_turns_the_recovery_off() {
        assert!(enabled(true));
        assert!(!enabled(false));
    }

    #[test]
    fn no_wait_retries_at_once() {
        assert_eq!(
            retry(RunReason::EndedUnmet, 0, 100, 100, 0),
            Retry::Go {
                attempt: 1,
                limit: 1
            }
        );
    }

    #[test]
    fn only_a_limit_or_a_sign_in_changes_the_agent() {
        let targets = vec!["A-2".to_owned(), "A-3".to_owned()];
        assert_eq!(
            switch(RunReason::RateLimited, 0, &targets),
            Switch::Go("A-2".into())
        );
        assert_eq!(
            switch(RunReason::AuthRequired, 1, &targets),
            Switch::Go("A-2".into())
        );
        assert_eq!(switch(RunReason::Failed, 0, &targets), Switch::Not);
        assert_eq!(switch(RunReason::Stalled, 0, &targets), Switch::Not);
        assert_eq!(switch(RunReason::RateLimited, 0, &[]), Switch::NoTarget);
        assert_eq!(
            switch(RunReason::RateLimited, MAX_SWITCHES, &targets),
            Switch::Exhausted
        );
    }
}
