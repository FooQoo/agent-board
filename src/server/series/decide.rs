//! What a series does next. A pure function of the epic's order, what each card and its run look
//! like now, and which cards the series has started; the driver gathers the facts and acts.

use std::collections::{HashMap, HashSet};

use crate::domain::{Column, RunState};
use crate::rap::SeriesStop;

/// How a card's latest run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Run {
    None,
    /// Queued or running.
    Active,
    Ended {
        exit_code: Option<i64>,
        stopped: bool,
    },
    /// It failed and the scheduler is about to retry it. The series gives such a run up.
    Retrying {
        exit_code: i64,
    },
}

/// What the decision needs to know about a card.
#[derive(Debug, Clone)]
pub(super) struct Card {
    pub lane: Column,
    pub agent_status: RunState,
    /// Assigned to a person: the series leaves it alone.
    pub human: bool,
    pub draft: bool,
    pub archived: bool,
    /// It has an agent whose tool can run it.
    pub has_tool: bool,
    pub awaiting_answer: bool,
    pub run: Run,
    /// The work item of the latest run, when the card has run.
    pub work_id: Option<i64>,
}

/// The outcome of one look at the epic.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Decision {
    /// Why the series must stop; nothing else is done then.
    pub stop: Option<SeriesStop>,
    /// The cards of the current wave to start, in order.
    pub start: Vec<i64>,
    /// The cards that are running or queued in the current wave.
    pub active: Vec<i64>,
}

fn stop(kind: &str, task: i64, message: String) -> Decision {
    Decision {
        stop: Some(SeriesStop {
            kind: kind.to_owned(),
            task_id: Some(task),
            message,
        }),
        ..Decision::default()
    }
}

/// Judges the waves in order. A wave starts when every card before it has ended well or is
/// not the series' to run; the cards of one wave start together, as far as the session slots go.
pub(super) fn decide(
    waves: &[Vec<i64>],
    cards: &HashMap<i64, Card>,
    started: &HashSet<i64>,
) -> Decision {
    for wave in waves {
        let mut current = Decision::default();
        for &id in wave {
            let Some(card) = cards.get(&id) else { continue };
            if card.archived || card.draft || matches!(card.lane, Column::Done | Column::Backlog) {
                continue;
            }
            if card.awaiting_answer {
                return stop("question", id, format!("Card {id} waits for an answer."));
            }
            let person_stopped = matches!(card.run, Run::Ended { stopped: true, .. });
            // The board runs a card's session as Running and puts it back to Paused when the
            // process ends, so a card whose board run is over is judged by how the run ended, not
            // by that pause. The pause shows a moment before the run's own record says it ended, so
            // a run still recorded as active counts as the board's too.
            let own_run_over = matches!(
                card.run,
                Run::Ended { stopped: false, .. } | Run::Retrying { .. } | Run::Active
            );
            if card.lane == Column::Doing
                && ((card.agent_status == RunState::Paused && !own_run_over) || person_stopped)
            {
                return stop("paused", id, format!("Card {id} was paused or stopped."));
            }
            if started.contains(&id)
                && let Run::Retrying { exit_code } = card.run
            {
                return stop(
                    "failed",
                    id,
                    format!("The run of card {id} failed (exit code {exit_code})."),
                );
            }
            if let (true, Run::Ended { exit_code, stopped }) = (started.contains(&id), card.run)
                && (stopped || exit_code != Some(0))
            {
                return match exit_code {
                    Some(code) => stop(
                        "failed",
                        id,
                        format!("The run of card {id} failed (exit code {code})."),
                    ),
                    None => stop(
                        "failed",
                        id,
                        format!("The run of card {id} ended without an exit code."),
                    ),
                };
            }
            if matches!(card.run, Run::Active | Run::Retrying { .. }) {
                current.active.push(id);
            } else if (card.lane == Column::Todo || failed_board_run(card))
                && !card.human
                && !started.contains(&id)
                && !matches!(card.run, Run::Ended { stopped: true, .. })
            {
                if !card.has_tool {
                    return stop(
                        "no_tool",
                        id,
                        format!("Card {id} has no agent with a tool."),
                    );
                }
                current.start.push(id);
            }
        }
        if !current.active.is_empty() || !current.start.is_empty() {
            return current;
        }
    }
    stop_nothing_left()
}

/// A card in Doing whose last board run failed: the board moved it there when it launched the
/// run, so pressing the control again runs it again, as it would a card still in Todo.
fn failed_board_run(card: &Card) -> bool {
    card.lane == Column::Doing
        && matches!(card.run, Run::Ended { stopped: false, exit_code } if exit_code != Some(0))
}

/// Whether the series has a card ready to start but every session slot is taken, so it waits
/// for one to free up instead of starting it. Only the slots are judged here; a taken workspace
/// or a card's own run shows as the card it is running.
pub(super) fn waits_for_slot(
    running: bool,
    next: Option<i64>,
    in_flight: usize,
    max_sessions: usize,
) -> bool {
    running && next.is_some() && in_flight >= max_sessions
}

fn stop_nothing_left() -> Decision {
    Decision {
        stop: Some(SeriesStop {
            kind: "nothing_left".to_owned(),
            task_id: None,
            message: "No runnable card remains.".to_owned(),
        }),
        ..Decision::default()
    }
}
