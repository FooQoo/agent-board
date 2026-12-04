use super::*;
use crate::domain::{Actor, RunFacts};

fn card(status: Column) -> CardSnapshot {
    CardSnapshot {
        id: 7,
        assignee: Assignee::Ai,
        status,
        agent_status: RunState::Idle,
        draft: None,
        archived: false,
        has_results: false,
    }
}

fn moved(card: &CardSnapshot, to: Column, actor: Actor, mode: MoveMode) -> MoveChecks {
    match plan_move(card, to, actor, mode).unwrap() {
        MovePlan::Move(checks) => checks,
        MovePlan::Send { .. } => panic!("a send"),
    }
}

#[test]
fn an_agent_cannot_change_a_done_card() {
    assert_eq!(
        ensure_ai_task_not_done(7, Column::Done, Actor::Ai),
        Err(CliError::TaskIsDone { id: 7 })
    );
    assert!(ensure_ai_task_not_done(7, Column::Done, Actor::Human).is_ok());
    assert!(ensure_ai_task_not_done(7, Column::Doing, Actor::Ai).is_ok());
}

#[test]
fn a_move_checks_the_lane_the_person_saw() {
    let mut c = card(Column::Todo);
    assert_eq!(
        check_move_target(&c, Some(Column::Doing), Actor::Human),
        Err(CliError::TaskStatusChanged {
            id: 7,
            current: "todo"
        })
    );
    assert!(check_move_target(&c, Some(Column::Todo), Actor::Human).is_ok());
    c.archived = true;
    assert_eq!(
        check_move_target(&c, None, Actor::Human),
        Err(CliError::TaskArchived { id: 7 })
    );
}

#[test]
fn the_command_line_never_moves_a_draft() {
    let mut c = card(Column::Todo);
    c.draft = Some(Draft::Human);
    for mode in [MoveMode::Agent, MoveMode::AgentConfirmed] {
        assert_eq!(
            plan_move(&c, Column::Doing, Actor::Human, mode),
            Err(CliError::TaskIsDraft { id: 7 })
        );
    }
    assert!(plan_move(&c, Column::Doing, Actor::Human, MoveMode::User).is_ok());
}

#[test]
fn only_a_send_takes_a_card_out_of_the_backlog() {
    let c = card(Column::Backlog);
    assert_eq!(
        plan_move(&c, Column::Todo, Actor::Ai, MoveMode::AgentConfirmed),
        Ok(MovePlan::Send { confirmed: true })
    );
    assert_eq!(
        plan_move(&c, Column::Doing, Actor::Ai, MoveMode::Agent),
        Err(CliError::TaskInBacklog { id: 7 })
    );
    let checks = moved(&c, Column::Doing, Actor::Human, MoveMode::UserConfirmed);
    assert!(checks.open_questions && checks.confirmed);
    assert!(checks.ready_to_work && checks.agent_live && checks.changes_lane);
    let mut draft = c.clone();
    draft.draft = Some(Draft::Human);
    assert_eq!(
        plan_move(&draft, Column::Done, Actor::Human, MoveMode::User),
        Err(CliError::TaskIsDraft { id: 7 })
    );
}

#[test]
fn only_a_person_takes_an_unstarted_todo_card_back_to_the_backlog() {
    let c = card(Column::Todo);
    assert!(matches!(
        plan_move(&c, Column::Backlog, Actor::Ai, MoveMode::Agent),
        Err(CliError::HumanOnly { .. })
    ));
    assert!(plan_move(&c, Column::Backlog, Actor::Human, MoveMode::User).is_ok());
    for edit in [
        |c: &mut CardSnapshot| c.status = Column::Doing,
        |c: &mut CardSnapshot| c.agent_status = RunState::Paused,
        |c: &mut CardSnapshot| c.has_results = true,
    ] {
        let mut started = c.clone();
        edit(&mut started);
        assert!(matches!(
            plan_move(&started, Column::Backlog, Actor::Human, MoveMode::User),
            Err(CliError::InvalidValue { .. })
        ));
    }
}

#[test]
fn an_agent_finishes_a_card_only_through_the_done_checks() {
    let checks = moved(
        &card(Column::Doing),
        Column::Done,
        Actor::Ai,
        MoveMode::Agent,
    );
    assert!(checks.ai_done && !checks.ready_to_work);
    let checks = moved(
        &card(Column::Doing),
        Column::Done,
        Actor::Human,
        MoveMode::User,
    );
    assert!(!checks.ai_done);
    assert!(matches!(
        plan_move(
            &card(Column::Doing),
            Column::Todo,
            Actor::Ai,
            MoveMode::Agent
        ),
        Err(CliError::HumanOnly { .. })
    ));
}

#[test]
fn a_move_to_the_same_lane_changes_nothing() {
    let checks = moved(
        &card(Column::Doing),
        Column::Doing,
        Actor::Human,
        MoveMode::User,
    );
    assert_eq!(checks, MoveChecks::default());
}

#[test]
fn a_send_refuses_archived_cards_and_drafts_and_skips_sent_cards() {
    assert_eq!(check_send(&card(Column::Backlog)), Ok(true));
    assert_eq!(check_send(&card(Column::Todo)), Ok(false));
    let mut c = card(Column::Backlog);
    c.draft = Some(Draft::Human);
    assert_eq!(check_send(&c), Err(CliError::TaskIsDraft { id: 7 }));
    c.archived = true;
    assert_eq!(check_send(&c), Err(CliError::TaskArchived { id: 7 }));
}

#[test]
fn only_a_person_confirms_open_questions() {
    let open = || vec!["Q-1".to_owned()];
    assert!(check_sender(Actor::Human, true, open()).is_ok());
    assert_eq!(
        check_sender(Actor::Human, false, open()),
        Err(CliError::SendWithOpenQuestions { ids: open() })
    );
    assert!(matches!(
        check_sender(Actor::Ai, true, Vec::new()),
        Err(CliError::HumanOnly { .. })
    ));
    assert!(check_sender(Actor::Ai, false, Vec::new()).is_ok());
}

#[test]
fn a_run_report_follows_the_lane_and_the_allowed_changes() {
    let doing = card(Column::Doing);
    assert!(check_run_report(&doing, RunState::Running, Actor::Ai).is_ok());
    assert_eq!(
        check_run_report(&card(Column::Backlog), RunState::Idle, Actor::Human),
        Err(CliError::TaskInBacklog { id: 7 })
    );
    assert_eq!(
        check_run_report(&card(Column::Todo), RunState::Running, Actor::Human),
        Err(CliError::InvalidStateForAssignee)
    );
    assert_eq!(
        check_run_report(&doing, RunState::Paused, Actor::Human),
        Err(CliError::InvalidStateChange {
            from: "idle",
            to: "paused"
        })
    );
    assert_eq!(
        check_run_report(&card(Column::Done), RunState::Idle, Actor::Ai),
        Err(CliError::TaskIsDone { id: 7 })
    );
    let mut draft = doing.clone();
    draft.draft = Some(Draft::Human);
    assert_eq!(
        check_run_report(&draft, RunState::Running, Actor::Human),
        Err(CliError::TaskIsDraft { id: 7 })
    );
}

#[test]
fn the_board_manages_a_card_only_while_a_run_is_open() {
    let open = RunFacts {
        open: true,
        ..RunFacts::default()
    };
    let ended = RunFacts::default();
    assert!(!is_board_managed(None, None));
    assert!(!is_board_managed(Some(&ended), Some(&ended)));
    assert!(is_board_managed(Some(&ended), Some(&open)));
    assert!(is_board_managed(Some(&open), None));
}
