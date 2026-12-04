//! The run state of a card as the scheduler's facts show it.
//!
//! The stored `agentStatus` of a card drifts: a session that was killed never says so. For a
//! card the board runs, the state is derived from the facts of its latest run instead. This
//! module holds the types and the pure rule; reading the facts is `crate::runtime::run_state`.

use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

use super::{Assignee, Column, RunState};

/// Why a card is in its run state. The codes are stable: automatic recovery and the screens
/// name them, so a code is never reused for another meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunReason {
    /// Idle: the card has no run yet.
    NotRun,
    /// Idle: the run was accepted and waits to start.
    Queued,
    /// Idle: the run waits for a free session slot of its agent.
    SlotWait,
    /// Idle: the run waits for its workspace to be released.
    WorkspaceWait,
    /// Paused: the session waits for a person's answer.
    AwaitingAnswer,
    /// Paused: a person stopped the run; a note or a new run resumes it.
    StoppedByPerson,
    /// Paused: the start failed and is retried at `retryAt`.
    RetryWait,
    /// Paused: the provider's usage limit holds the run until `retryAt`.
    RateLimited,
    /// Paused: the provider needs a person to sign in first.
    AuthRequired,
    /// Paused: the run failed and no retry is left.
    Failed,
    /// Paused: the run ended normally but the card is not done.
    EndedUnmet,
    /// Paused: the run stopped after the provider denied an operation; `detail` names it.
    Denied,
    /// Running: nothing was recorded for the stall time.
    Stalled,
}

impl RunReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotRun => "not_run",
            Self::Queued => "queued",
            Self::SlotWait => "slot_wait",
            Self::WorkspaceWait => "workspace_wait",
            Self::AwaitingAnswer => "awaiting_answer",
            Self::StoppedByPerson => "stopped_by_person",
            Self::RetryWait => "retry_wait",
            Self::RateLimited => "rate_limited",
            Self::AuthRequired => "auth_required",
            Self::Failed => "failed",
            Self::EndedUnmet => "ended_unmet",
            Self::Denied => "denied",
            Self::Stalled => "stalled",
        }
    }
}

/// Where a card's state came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StateSource {
    /// The card file: a card the board does not run (a manual or external session).
    Stored,
    /// Derived from the scheduler's facts.
    Scheduler,
}

/// The derived run state of a card with its reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStateInfo {
    pub state: RunState,
    pub reason: Option<RunReason>,
    /// What the reason names: the denied operations of `denied`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// When the card entered this state, when the scheduler knows.
    #[serde(default, with = "crate::clock::serde_opt_utc")]
    pub since: Option<DateTime<Utc>>,
    /// When a retry or the end of a limit comes; only with `retry_wait` and `rate_limited`.
    #[serde(default, with = "crate::clock::serde_opt_utc")]
    pub retry_at: Option<DateTime<Utc>>,
    /// Whether a session may take the card up now: it is not running, queued, or waiting for a
    /// retry or an answer.
    pub startable: bool,
    pub source: StateSource,
}

/// What the card itself says.
#[derive(Debug, Clone)]
pub struct CardFacts {
    pub assignee: Assignee,
    pub column: Column,
    pub draft: bool,
    pub archived: bool,
    pub awaiting_answer: bool,
    pub acceptance_done: u32,
    pub acceptance_total: u32,
    /// The value in the card file.
    pub stored: RunState,
    /// When the value in the card file last changed (Unix seconds).
    pub reported_at: Option<i64>,
    /// The latest time anything was recorded or achieved on the card (Unix seconds).
    pub last_activity: Option<i64>,
}

/// What the scheduler knows about the latest run started from a card (Unix seconds).
#[derive(Debug, Clone, Default)]
pub struct RunFacts {
    /// The run is not finished: its work item is not done or canceled.
    pub open: bool,
    /// The run was accepted and has no session yet.
    pub ready: bool,
    /// A dispatch holds a session slot: the provider process lives or is being stopped.
    pub dispatched: bool,
    pub waiting_reason: Option<String>,
    pub retry_at: Option<i64>,
    pub stopped_at: Option<i64>,
    pub ended_at: Option<i64>,
    pub exit_code: Option<i64>,
    pub denied_tools: Vec<String>,
    pub linked_at: i64,
    pub started_at: Option<i64>,
    pub state_changed_at: Option<i64>,
    pub slot_wait: bool,
    pub workspace_wait: bool,
    /// The folder the run's session works in, while it holds a reservation.
    pub workspace_path: Option<String>,
}

/// The rule's clock and the stall time.
#[derive(Debug, Clone, Copy)]
pub struct Policy {
    pub now: i64,
    pub stall_secs: i64,
}

fn time(secs: Option<i64>) -> Option<DateTime<Utc>> {
    secs.and_then(|s| Utc.timestamp_opt(s, 0).single())
}

fn info(state: RunState, reason: Option<RunReason>, source: StateSource) -> RunStateInfo {
    let startable = match (state, reason) {
        (RunState::Running, _) => false,
        (_, Some(reason)) => !matches!(
            reason,
            RunReason::Queued
                | RunReason::SlotWait
                | RunReason::WorkspaceWait
                | RunReason::AwaitingAnswer
                | RunReason::RetryWait
                | RunReason::RateLimited
        ),
        (_, None) => true,
    };
    RunStateInfo {
        state,
        reason,
        detail: None,
        since: None,
        retry_at: None,
        startable,
        source,
    }
}

/// The run state of a card, from the top rule that applies.
pub fn derive_run_state(card: &CardFacts, run: Option<&RunFacts>, policy: &Policy) -> RunStateInfo {
    use RunReason as R;
    let scheduler = StateSource::Scheduler;
    if card.assignee != Assignee::Ai
        || card.draft
        || card.archived
        || matches!(card.column, Column::Backlog | Column::Done)
    {
        return info(RunState::Idle, None, scheduler);
    }
    let Some(run) = run.filter(|run| !reported_after(card, run)) else {
        return match card.stored {
            RunState::Idle => info(RunState::Idle, Some(R::NotRun), StateSource::Stored),
            stored => info(stored, None, StateSource::Stored),
        };
    };
    let since = time(
        run.state_changed_at
            .or(run.started_at)
            .or(Some(run.linked_at)),
    );
    let mut out = if run.dispatched {
        live(card, run, policy)
    } else if let Some(stopped) = run.stopped_at {
        let mut out = info(RunState::Paused, Some(R::StoppedByPerson), scheduler);
        out.since = time(run.state_changed_at.or(Some(stopped)));
        out
    } else if let Some(reason) = run.waiting_reason.as_deref().filter(|_| run.open) {
        waiting(card, run, reason)
    } else if run.ended_at.is_some() {
        ended(card, run)
    } else if run.open && run.ready {
        let reason = if run.slot_wait {
            R::SlotWait
        } else if run.workspace_wait {
            R::WorkspaceWait
        } else {
            R::Queued
        };
        info(RunState::Idle, Some(reason), scheduler)
    } else {
        info(RunState::Idle, Some(R::NotRun), scheduler)
    };
    out.since = out.since.or(since);
    out
}

/// Whether a running or paused state was reported for the card after its run was over, by a
/// person or a session outside the board: the card follows the report, as a card without a run
/// does. A run that is open, or a report from before the run's last fact, leaves the run in
/// charge. A lane move stores idle and is no report, so a card moved after a failed run still
/// shows why the run stopped.
fn reported_after(card: &CardFacts, run: &RunFacts) -> bool {
    if run.open || run.dispatched || card.stored == RunState::Idle {
        return false;
    }
    let last = [
        Some(run.linked_at),
        run.started_at,
        run.state_changed_at,
        run.stopped_at,
        run.ended_at,
    ]
    .into_iter()
    .flatten()
    .max();
    matches!((card.reported_at, last), (Some(at), Some(last)) if at > last)
}

/// A session slot is held: the provider process lives, in a turn or between turns.
fn live(card: &CardFacts, run: &RunFacts, policy: &Policy) -> RunStateInfo {
    let scheduler = StateSource::Scheduler;
    if card.awaiting_answer {
        return info(RunState::Paused, Some(RunReason::AwaitingAnswer), scheduler);
    }
    let quiet_since = [
        card.last_activity,
        run.state_changed_at,
        run.started_at,
        Some(run.linked_at),
    ]
    .into_iter()
    .flatten()
    .max();
    let stalled = quiet_since.is_some_and(|at| policy.now - at >= policy.stall_secs);
    let reason = stalled.then_some(RunReason::Stalled);
    info(RunState::Running, reason, scheduler)
}

/// The run holds no session and the scheduler records why.
fn waiting(card: &CardFacts, run: &RunFacts, reason: &str) -> RunStateInfo {
    use RunReason as R;
    let scheduler = StateSource::Scheduler;
    let (reason, retry_at) = match reason {
        "retry_wait" => (R::RetryWait, run.retry_at),
        "rate_limited" => (R::RateLimited, run.retry_at),
        "auth_required" => (R::AuthRequired, None),
        "awaiting_input" => (R::AwaitingAnswer, None),
        _ => (R::Failed, None),
    };
    // A wait for an answer that was given is cleared by the scheduler; until then the card
    // shows the question only while the card still has one.
    if reason == R::AwaitingAnswer && !card.awaiting_answer {
        return info(RunState::Idle, Some(R::Queued), scheduler);
    }
    let mut out = info(RunState::Paused, Some(reason), scheduler);
    out.retry_at = time(retry_at);
    out
}

/// The run ended and the card is not done.
fn ended(card: &CardFacts, run: &RunFacts) -> RunStateInfo {
    use RunReason as R;
    let scheduler = StateSource::Scheduler;
    let met = card.acceptance_total > 0 && card.acceptance_done >= card.acceptance_total;
    let mut out = if run.exit_code != Some(0) {
        info(RunState::Paused, Some(R::Failed), scheduler)
    } else if !run.denied_tools.is_empty() && !met {
        let mut out = info(RunState::Paused, Some(R::Denied), scheduler);
        out.detail = Some(run.denied_tools.join(", "));
        out
    } else {
        info(RunState::Paused, Some(R::EndedUnmet), scheduler)
    };
    out.since = time(run.state_changed_at.or(run.ended_at));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> CardFacts {
        CardFacts {
            assignee: Assignee::Ai,
            column: Column::Doing,
            draft: false,
            archived: false,
            awaiting_answer: false,
            acceptance_done: 1,
            acceptance_total: 3,
            stored: RunState::Idle,
            reported_at: None,
            last_activity: None,
        }
    }

    fn run() -> RunFacts {
        RunFacts {
            open: true,
            linked_at: 1_000,
            ..RunFacts::default()
        }
    }

    const POLICY: Policy = Policy {
        now: 1_000 + 60,
        stall_secs: 1_800,
    };

    fn derive(card: &CardFacts, run: &RunFacts) -> (RunState, Option<RunReason>) {
        let out = derive_run_state(card, Some(run), &POLICY);
        (out.state, out.reason)
    }

    #[test]
    fn a_card_the_board_does_not_run_keeps_its_stored_state() {
        let mut c = card();
        c.stored = RunState::Running;
        let out = derive_run_state(&c, None, &POLICY);
        assert_eq!(
            (out.state, out.source),
            (RunState::Running, StateSource::Stored)
        );
        c.stored = RunState::Idle;
        let out = derive_run_state(&c, None, &POLICY);
        assert_eq!(out.reason, Some(RunReason::NotRun));
    }

    #[test]
    fn a_report_after_the_run_is_over_shows() {
        let mut r = run();
        r.ended_at = Some(1_050);
        r.exit_code = Some(0);
        r.open = false;
        let mut c = card();
        c.stored = RunState::Running;
        c.reported_at = Some(1_050);
        assert_eq!(
            derive(&c, &r),
            (RunState::Paused, Some(RunReason::EndedUnmet))
        );
        c.reported_at = Some(1_051);
        let out = derive_run_state(&c, Some(&r), &POLICY);
        assert_eq!(
            (out.state, out.source),
            (RunState::Running, StateSource::Stored)
        );
        // A lane move stores idle: the card still shows why the run stopped.
        c.stored = RunState::Idle;
        assert_eq!(
            derive(&c, &r),
            (RunState::Paused, Some(RunReason::EndedUnmet))
        );
        // While the run is open, the run decides.
        c.stored = RunState::Running;
        r.open = true;
        assert_eq!(
            derive(&c, &r),
            (RunState::Paused, Some(RunReason::EndedUnmet))
        );
    }

    #[test]
    fn cards_outside_the_run_are_idle() {
        let mut r = run();
        r.dispatched = true;
        for edit in [
            |c: &mut CardFacts| c.assignee = Assignee::Human,
            |c: &mut CardFacts| c.draft = true,
            |c: &mut CardFacts| c.archived = true,
            |c: &mut CardFacts| c.column = Column::Done,
            |c: &mut CardFacts| c.column = Column::Backlog,
        ] {
            let mut c = card();
            edit(&mut c);
            assert_eq!(derive(&c, &r), (RunState::Idle, None));
        }
    }

    #[test]
    fn a_queued_run_is_idle_with_the_reason_it_waits() {
        let mut r = run();
        r.ready = true;
        assert_eq!(
            derive(&card(), &r),
            (RunState::Idle, Some(RunReason::Queued))
        );
        r.workspace_wait = true;
        assert_eq!(
            derive(&card(), &r),
            (RunState::Idle, Some(RunReason::WorkspaceWait))
        );
        r.slot_wait = true;
        assert_eq!(
            derive(&card(), &r),
            (RunState::Idle, Some(RunReason::SlotWait))
        );
        assert!(!derive_run_state(&card(), Some(&r), &POLICY).startable);
    }

    #[test]
    fn a_live_session_is_running_until_it_stalls() {
        let mut r = run();
        r.dispatched = true;
        assert_eq!(derive(&card(), &r), (RunState::Running, None));
        let late = Policy {
            now: 1_000 + 1_800,
            ..POLICY
        };
        let out = derive_run_state(&card(), Some(&r), &late);
        assert_eq!(out.reason, Some(RunReason::Stalled));
        let mut c = card();
        c.last_activity = Some(1_000 + 1_000);
        let out = derive_run_state(&c, Some(&r), &late);
        assert_eq!(out.reason, None);
    }

    #[test]
    fn a_live_session_with_a_question_is_paused_for_the_answer() {
        let mut r = run();
        r.dispatched = true;
        let mut c = card();
        c.awaiting_answer = true;
        assert_eq!(
            derive(&c, &r),
            (RunState::Paused, Some(RunReason::AwaitingAnswer))
        );
    }

    #[test]
    fn a_stop_by_a_person_can_resume() {
        let mut r = run();
        r.stopped_at = Some(1_030);
        r.ended_at = Some(1_031);
        let out = derive_run_state(&card(), Some(&r), &POLICY);
        assert_eq!(out.reason, Some(RunReason::StoppedByPerson));
        assert!(out.startable);
    }

    #[test]
    fn waits_name_their_time_or_cause() {
        let mut r = run();
        r.ready = true;
        r.retry_at = Some(2_000);
        for (code, reason) in [
            ("retry_wait", RunReason::RetryWait),
            ("rate_limited", RunReason::RateLimited),
            ("auth_required", RunReason::AuthRequired),
            ("retry_exhausted", RunReason::Failed),
        ] {
            r.waiting_reason = Some(code.to_owned());
            let out = derive_run_state(&card(), Some(&r), &POLICY);
            assert_eq!((out.state, out.reason), (RunState::Paused, Some(reason)));
            assert_eq!(
                out.retry_at.is_some(),
                reason == RunReason::RetryWait || reason == RunReason::RateLimited
            );
        }
    }

    #[test]
    fn an_ended_run_tells_failure_denial_and_unmet_conditions_apart() {
        let mut r = run();
        r.ended_at = Some(1_050);
        r.exit_code = Some(0);
        assert_eq!(
            derive(&card(), &r),
            (RunState::Paused, Some(RunReason::EndedUnmet))
        );
        r.denied_tools = vec!["Bash(git push)".to_owned()];
        let out = derive_run_state(&card(), Some(&r), &POLICY);
        assert_eq!(out.reason, Some(RunReason::Denied));
        assert_eq!(out.detail.as_deref(), Some("Bash(git push)"));
        r.exit_code = Some(1);
        assert_eq!(
            derive(&card(), &r),
            (RunState::Paused, Some(RunReason::Failed))
        );
    }
}
