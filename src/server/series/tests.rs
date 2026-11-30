use std::collections::{HashMap, HashSet};

use super::decide::{Card, Decision, Run, decide};
use crate::domain::{Column, RunState};

fn todo() -> Card {
    Card {
        lane: Column::Todo,
        agent_status: RunState::Idle,
        human: false,
        draft: false,
        archived: false,
        has_tool: true,
        awaiting_answer: false,
        run: Run::None,
        work_id: None,
    }
}

fn ended(exit_code: Option<i64>, stopped: bool) -> Run {
    Run::Ended { exit_code, stopped }
}

fn judge(waves: &[&[i64]], cards: &[(i64, Card)], started: &[i64]) -> Decision {
    let waves: Vec<Vec<i64>> = waves.iter().map(|w| w.to_vec()).collect();
    let cards: HashMap<i64, Card> = cards.iter().cloned().collect();
    decide(
        &waves,
        &cards,
        &started.iter().copied().collect::<HashSet<_>>(),
    )
}

fn kind(decision: &Decision) -> &str {
    decision.stop.as_ref().map_or("", |s| s.kind.as_str())
}

#[test]
fn the_first_runnable_card_of_the_first_wave_starts() {
    let d = judge(&[&[1], &[2]], &[(1, todo()), (2, todo())], &[]);
    assert_eq!(d.start, vec![1]);
    assert!(d.stop.is_none());
}

#[test]
fn a_wave_starts_all_its_cards_and_the_next_wave_waits_for_them() {
    let cards = [(1, todo()), (2, todo()), (3, todo())];
    assert_eq!(judge(&[&[1, 2], &[3]], &cards, &[]).start, vec![1, 2]);
    let mut running = cards.clone();
    running[0].1.run = Run::Active;
    running[0].1.lane = Column::Doing;
    let d = judge(&[&[1, 2], &[3]], &running, &[1]);
    assert_eq!((d.start, d.active), (vec![2], vec![1]));
}

#[test]
fn a_card_that_ended_well_lets_the_next_wave_start() {
    let mut first = todo();
    first.lane = Column::Done;
    first.run = ended(Some(0), false);
    let d = judge(&[&[1], &[2]], &[(1, first), (2, todo())], &[1]);
    assert_eq!(d.start, vec![2]);
}

#[test]
fn a_card_that_ended_well_but_stayed_in_todo_is_not_started_again() {
    let mut first = todo();
    first.run = ended(Some(0), false);
    let d = judge(&[&[1], &[2]], &[(1, first), (2, todo())], &[1]);
    assert_eq!(d.start, vec![2]);
}

#[test]
fn a_failed_run_stops_the_series_with_the_card_and_the_code() {
    let mut first = todo();
    first.run = ended(Some(2), false);
    let d = judge(&[&[1], &[2]], &[(1, first), (2, todo())], &[1]);
    assert_eq!(kind(&d), "failed");
    let stop = d.stop.unwrap();
    assert_eq!(stop.task_id, Some(1));
    assert!(stop.message.contains("exit code 2"), "{}", stop.message);
    assert!(d.start.is_empty());
}

#[test]
fn a_run_killed_by_a_signal_is_a_failure() {
    let mut first = todo();
    first.run = ended(None, false);
    assert_eq!(kind(&judge(&[&[1]], &[(1, first)], &[1])), "failed");
}

#[test]
fn an_open_question_stops_the_series_even_after_a_good_exit() {
    let mut first = todo();
    first.lane = Column::Doing;
    first.agent_status = RunState::Paused;
    first.awaiting_answer = true;
    first.run = ended(Some(0), false);
    let d = judge(&[&[1], &[2]], &[(1, first), (2, todo())], &[1]);
    assert_eq!(kind(&d), "question");
}

#[test]
fn a_paused_or_stopped_card_stops_the_series() {
    let mut paused = todo();
    paused.lane = Column::Doing;
    paused.agent_status = RunState::Paused;
    assert_eq!(kind(&judge(&[&[1]], &[(1, paused)], &[])), "paused");
    let mut stopped = todo();
    stopped.lane = Column::Doing;
    stopped.run = ended(None, true);
    assert_eq!(kind(&judge(&[&[1]], &[(1, stopped)], &[1])), "paused");
}

/// The board moves a card to Doing and runs it when it launches the session, and the end of the
/// process puts it back to Paused: that pause is not a person's.
fn after_board_run(exit_code: Option<i64>) -> Card {
    let mut card = todo();
    card.lane = Column::Doing;
    card.agent_status = RunState::Paused;
    card.run = ended(exit_code, false);
    card
}

#[test]
fn the_pause_at_the_end_of_a_board_run_is_judged_by_how_the_run_ended() {
    let good = after_board_run(Some(0));
    let d = judge(&[&[1], &[2]], &[(1, good), (2, todo())], &[1]);
    assert_eq!(d.start, vec![2]);
    let failed = after_board_run(Some(3));
    let d = judge(&[&[1], &[2]], &[(1, failed), (2, todo())], &[1]);
    assert_eq!(kind(&d), "failed");
}

#[test]
fn pressing_again_runs_a_failed_card_in_doing_again() {
    let failed = after_board_run(Some(3));
    let d = judge(&[&[1], &[2]], &[(1, failed), (2, todo())], &[]);
    assert_eq!(d.start, vec![1]);
    // A card that ended well in Doing is not run again.
    let good = after_board_run(Some(0));
    let d = judge(&[&[1], &[2]], &[(1, good), (2, todo())], &[]);
    assert_eq!(d.start, vec![2]);
}

#[test]
fn a_card_without_a_tool_stops_the_series() {
    let mut card = todo();
    card.has_tool = false;
    let d = judge(&[&[1]], &[(1, card)], &[]);
    assert_eq!(kind(&d), "no_tool");
    assert_eq!(d.stop.unwrap().task_id, Some(1));
}

#[test]
fn cards_that_are_not_the_series_to_run_are_skipped() {
    let mut human = todo();
    human.human = true;
    let mut draft = todo();
    draft.draft = true;
    let mut backlog = todo();
    backlog.lane = Column::Backlog;
    let mut working = todo();
    working.lane = Column::Doing;
    let cards = [
        (1, human),
        (2, draft),
        (3, backlog),
        (4, working),
        (5, todo()),
    ];
    let waves: [&[i64]; 5] = [&[1], &[2], &[3], &[4], &[5]];
    assert_eq!(judge(&waves, &cards, &[]).start, vec![5]);
}

#[test]
fn nothing_runnable_stops_the_series_with_that_reason() {
    let mut done = todo();
    done.lane = Column::Done;
    let d = judge(&[&[1]], &[(1, done)], &[]);
    assert_eq!(kind(&d), "nothing_left");
    assert_eq!(kind(&judge(&[], &[], &[])), "nothing_left");
}

#[test]
fn a_started_card_is_never_started_twice() {
    let d = judge(&[&[1]], &[(1, todo())], &[1]);
    assert!(d.start.is_empty());
    assert_eq!(kind(&d), "nothing_left");
}

#[test]
fn a_failed_run_waiting_for_its_retry_stops_the_series_but_only_waits_when_not_ours() {
    let mut card = todo();
    card.run = Run::Retrying { exit_code: 1 };
    let cards = [(1, card), (2, todo())];
    assert_eq!(kind(&judge(&[&[1], &[2]], &cards, &[1])), "failed");
    // A retry of a run the series did not start is only a run in progress.
    let d = judge(&[&[1], &[2]], &cards, &[]);
    assert_eq!((d.active, d.start.is_empty()), (vec![1], true));
}

#[test]
fn a_ready_card_waits_for_a_free_session_slot_only_while_the_series_runs() {
    use super::decide::waits_for_slot;
    assert!(waits_for_slot(true, Some(2), 1, 1));
    assert!(!waits_for_slot(true, Some(2), 0, 1));
    assert!(!waits_for_slot(true, None, 1, 1));
    assert!(!waits_for_slot(false, Some(2), 1, 1));
}
