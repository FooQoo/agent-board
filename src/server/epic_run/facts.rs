//! What an epic's run looks at: its cards in order, how they stand, and the judgment the board
//! shows. The judgment is a pure function of those facts and of how the parent session's run
//! stands, so the screen and the start agree and a restart changes nothing.

use std::collections::HashMap;

use serde::Serialize;

use crate::business::store::FileStore;
use crate::business::store::reader::ProjectSnapshot;
use crate::business::store::validate::EpicId;
use crate::domain::{Assignee, CardFacts, Column, ProjectId, RunState};
use crate::error::CliError;
use crate::server::epic_order::ordered_waves;
use crate::system::runs::state::view;

/// What the run needs to know about a card.
#[derive(Debug, Clone)]
pub(crate) struct Card {
    pub title: String,
    pub lane: Column,
    pub human: bool,
    pub draft: bool,
    pub awaiting_answer: bool,
    /// The agent the card is given to; `None` while it has the first execution agent.
    pub agent_id: Option<String>,
    /// What the card's own file says to the run state rule: its acceptance conditions met, and
    /// when anything was last recorded on it.
    pub state: CardFacts,
    /// The card's acceptance conditions as they are checked now.
    pub conditions: Vec<Condition>,
    /// The results the card planned, each with whether one was registered for it.
    pub plans: Vec<PlanLine>,
    /// How many results the card has registered, planned or not.
    pub results: usize,
}

/// One acceptance condition of a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Condition {
    pub id: String,
    pub text: String,
    pub done: bool,
}

/// One planned result of a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlanLine {
    pub id: String,
    pub content: String,
    pub condition: String,
    pub is_final: bool,
    pub delivered: bool,
}

pub(crate) struct Facts {
    pub name: String,
    /// EPIC.md without its frontmatter.
    pub body: String,
    /// The cards of the epic in the order the epic sets (waves, then the rest in board order).
    pub order: Vec<i64>,
    pub cards: HashMap<i64, Card>,
}

impl Facts {
    /// The cards the run still has to do, in order: an AI card in Todo or Doing that is not a
    /// draft. A card of a person is not the run's to do.
    pub(crate) fn remaining(&self) -> Vec<i64> {
        self.order
            .iter()
            .copied()
            .filter(|id| {
                self.cards.get(id).is_some_and(|card| {
                    !card.human && !card.draft && matches!(card.lane, Column::Todo | Column::Doing)
                })
            })
            .collect()
    }
}

pub(crate) fn gather(
    files: &FileStore,
    project: &ProjectId,
    epic: &EpicId,
) -> Result<Facts, CliError> {
    gather_from(&view::board(files, project)?, epic)
}

/// The facts of `epic` in a read of its project.
pub(crate) fn gather_from(snapshot: &ProjectSnapshot, epic: &EpicId) -> Result<Facts, CliError> {
    let view = snapshot
        .epics
        .iter()
        .find(|candidate| candidate.id == *epic)
        .ok_or_else(|| CliError::EpicNotFound {
            id: epic.as_str().to_owned(),
        })?;
    let order = ordered_waves(view, &snapshot.tasks)
        .into_iter()
        .flatten()
        .collect();
    let cards = snapshot
        .tasks
        .iter()
        .filter(|task| task.epic_id.as_deref() == Some(epic.as_str()))
        .map(|task| {
            (
                task.id,
                Card {
                    title: task.title.clone(),
                    lane: task.task_status,
                    human: task.assignee == Assignee::Human,
                    draft: task.draft.is_some(),
                    awaiting_answer: task.awaiting_answer,
                    agent_id: task.agent_id.clone(),
                    state: crate::system::runs::state::card_facts(task),
                    conditions: task
                        .acceptance
                        .iter()
                        .map(|item| Condition {
                            id: item.id.clone(),
                            text: item.text.clone(),
                            done: item.done,
                        })
                        .collect(),
                    plans: task
                        .result_plans
                        .iter()
                        .map(|view| PlanLine {
                            id: view.plan.id.clone(),
                            content: view.plan.content.clone(),
                            condition: view.plan.condition.clone(),
                            is_final: view.plan.is_final,
                            delivered: view.delivered_result_version.is_some(),
                        })
                        .collect(),
                    results: task.results.len(),
                },
            )
        })
        .collect();
    Ok(Facts {
        name: view.name.clone(),
        body: view.body.clone(),
        order,
        cards,
    })
}

/// What the epic's own file says to the run state rule, from the cards the run still has to do:
/// the epic stands in for a card that is in Doing while any of them is, and holds the sum of
/// their conditions. With no card left it is done.
pub(crate) fn epic_card_facts(facts: &Facts) -> CardFacts {
    let remaining = facts.remaining();
    let open: Vec<&Card> = remaining.iter().map(|id| &facts.cards[id]).collect();
    CardFacts {
        assignee: Assignee::Ai,
        column: if open.is_empty() {
            Column::Done
        } else {
            Column::Doing
        },
        draft: false,
        archived: false,
        awaiting_answer: open.iter().any(|card| card.awaiting_answer),
        acceptance_done: open.iter().map(|card| card.state.acceptance_done).sum(),
        acceptance_total: open.iter().map(|card| card.state.acceptance_total).sum(),
        stored: RunState::Idle,
        reported_at: None,
        last_activity: facts
            .cards
            .values()
            .filter_map(|card| card.state.last_activity)
            .max(),
    }
}

/// How the run of the parent session stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Run {
    None,
    /// Queued or running (a failed run that waits for its retry counts: the scheduler retries).
    Active,
    Ended {
        exit_code: Option<i64>,
        stopped: bool,
    },
}

/// Whether the epic has an agent that can run it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Agent {
    None,
    /// The agent was removed, or it has no tool.
    Unusable,
    Ready,
}

/// Why the run is not going on, or why it cannot start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Stop {
    /// `no_agent`, `question`, `paused`, `failed`, `person`, `ended`, or `nothing_left`.
    pub kind: &'static str,
    /// The card the reason is about, when it is about one.
    pub task_id: Option<i64>,
    pub message: String,
}

fn stop(kind: &'static str, task_id: Option<i64>, message: impl Into<String>) -> Stop {
    Stop {
        kind,
        task_id,
        message: message.into(),
    }
}

/// The run of an epic as the board shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct View {
    /// `idle`: nothing has run or nothing can start; `running`; `stopped`: it ran and stopped.
    pub state: &'static str,
    pub stop: Option<Stop>,
    /// The first card that is not done, while the run goes.
    pub current_task_id: Option<i64>,
    pub remaining_task_ids: Vec<i64>,
    /// Whether the epic has run: its log can be opened.
    pub has_run: bool,
}

/// The state of the run and the reason it is not going on, when there is one.
pub(crate) fn judge(facts: &Facts, agent: Agent, run: Run) -> (&'static str, Option<Stop>) {
    let remaining = facts.remaining();
    let first = remaining.first().copied();
    if run == Run::Active {
        return ("running", None);
    }
    if first.is_none() {
        return (
            "idle",
            Some(stop("nothing_left", None, "No card is left to run.")),
        );
    }
    if let Some(&id) = remaining.iter().find(|id| facts.cards[id].awaiting_answer) {
        return (
            "stopped",
            Some(stop(
                "question",
                Some(id),
                format!("Card {id} waits for an answer."),
            )),
        );
    }
    let state = if run == Run::None { "idle" } else { "stopped" };
    let ended = match run {
        Run::Ended { stopped: true, .. } => {
            Some(stop("person", first, "A person stopped the run."))
        }
        Run::Ended {
            exit_code: Some(0), ..
        } => Some(stop(
            "ended",
            first,
            "The session ended before every card was done.",
        )),
        Run::Ended { exit_code, .. } => Some(stop(
            "failed",
            first,
            match exit_code {
                Some(code) => format!("The run failed (exit code {code})."),
                None => "The run ended without an exit code.".to_owned(),
            },
        )),
        _ => None,
    };
    if ended.is_some() {
        return (state, ended);
    }
    match agent {
        Agent::None => (
            state,
            Some(stop(
                "no_agent",
                None,
                "No agent can run this epic; give its cards an agent, or give an agent the execution role.",
            )),
        ),
        Agent::Unusable => (
            state,
            Some(stop(
                "no_agent",
                None,
                "The agent of the epic's cards has no tool; choose a tool for it in settings.",
            )),
        ),
        Agent::Ready => (state, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(lane: Column) -> Card {
        Card {
            title: "t".into(),
            lane,
            human: false,
            draft: false,
            awaiting_answer: false,
            agent_id: None,
            state: CardFacts {
                assignee: Assignee::Ai,
                column: lane,
                draft: false,
                archived: false,
                awaiting_answer: false,
                acceptance_done: 1,
                acceptance_total: 2,
                stored: RunState::Idle,
                reported_at: None,
                last_activity: Some(100),
            },
            conditions: Vec::new(),
            plans: Vec::new(),
            results: 0,
        }
    }

    fn facts(cards: &[(i64, Card)]) -> Facts {
        Facts {
            name: "E".into(),
            body: String::new(),
            order: cards.iter().map(|(id, _)| *id).collect(),
            cards: cards.iter().cloned().collect(),
        }
    }

    fn kind(judged: &(&'static str, Option<Stop>)) -> &'static str {
        judged.1.as_ref().map_or("", |s| s.kind)
    }

    #[test]
    fn remaining_cards_are_the_ai_cards_in_todo_or_doing_in_order() {
        let mut human = card(Column::Todo);
        human.human = true;
        let mut draft = card(Column::Todo);
        draft.draft = true;
        let f = facts(&[
            (1, card(Column::Done)),
            (2, card(Column::Doing)),
            (3, human),
            (4, draft),
            (5, card(Column::Backlog)),
            (6, card(Column::Todo)),
        ]);
        assert_eq!(f.remaining(), vec![2, 6]);
    }

    #[test]
    fn an_epic_that_can_start_is_idle_and_one_without_an_agent_says_why() {
        let f = facts(&[(1, card(Column::Todo))]);
        assert_eq!(judge(&f, Agent::Ready, Run::None), ("idle", None));
        assert_eq!(kind(&judge(&f, Agent::None, Run::None)), "no_agent");
        assert_eq!(kind(&judge(&f, Agent::Unusable, Run::None)), "no_agent");
        let done = facts(&[(1, card(Column::Done))]);
        assert_eq!(kind(&judge(&done, Agent::Ready, Run::None)), "nothing_left");
    }

    #[test]
    fn a_run_in_progress_is_running_whatever_else_holds() {
        let f = facts(&[(1, card(Column::Doing))]);
        assert_eq!(judge(&f, Agent::None, Run::Active), ("running", None));
    }

    #[test]
    fn a_run_that_ended_says_how_and_at_which_card() {
        let f = facts(&[(1, card(Column::Done)), (2, card(Column::Doing))]);
        let ended = |exit_code, stopped| Run::Ended { exit_code, stopped };
        let failed = judge(&f, Agent::Ready, ended(Some(3), false));
        assert_eq!((failed.0, kind(&failed)), ("stopped", "failed"));
        assert_eq!(failed.1.unwrap().task_id, Some(2));
        assert_eq!(
            kind(&judge(&f, Agent::Ready, ended(Some(0), false))),
            "ended"
        );
        assert_eq!(kind(&judge(&f, Agent::Ready, ended(None, true))), "person");
    }

    #[test]
    fn the_epic_stands_in_for_a_card_in_doing_with_the_sum_of_its_open_cards() {
        let mut asking = card(Column::Todo);
        asking.awaiting_answer = true;
        let f = facts(&[
            (1, card(Column::Done)),
            (2, card(Column::Doing)),
            (3, asking),
        ]);
        let epic = epic_card_facts(&f);
        assert_eq!(epic.column, Column::Doing);
        assert!(epic.awaiting_answer);
        assert_eq!((epic.acceptance_done, epic.acceptance_total), (2, 4));
        assert_eq!(epic.last_activity, Some(100));
        let done = facts(&[(1, card(Column::Done))]);
        assert_eq!(epic_card_facts(&done).column, Column::Done);
    }

    #[test]
    fn a_question_names_its_card() {
        let ended = Run::Ended {
            exit_code: Some(0),
            stopped: false,
        };
        let mut asking = card(Column::Doing);
        asking.awaiting_answer = true;
        let f = facts(&[(1, card(Column::Done)), (2, asking)]);
        let judged = judge(&f, Agent::Ready, ended);
        assert_eq!(kind(&judged), "question");
        assert_eq!(judged.1.unwrap().task_id, Some(2));
    }
}
