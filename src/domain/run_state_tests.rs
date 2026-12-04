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
