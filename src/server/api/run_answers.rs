//! Answers that continue a run of the board: when a person answers a question the agent of a
//! card's run, or of an epic's run, asked, the board gives the answer to that run, whichever way
//! it was given (the board, the phone, or `message answer`). It does for cards and epics what
//! [`super::plan_answers`] does for the planning session of a request.
//!
//! The answers are found from the files, every two seconds. A run that ended or stopped on its
//! question resumes its saved session with the answers as its first message, and the card goes
//! back to Running. A run that is going takes them as a note does: typed into a live session. A
//! run that is going but cannot be typed into is interrupted and resumed only while its card
//! waits for the answer; one that went on keeps working and reads the answer in the progress
//! table. The answers are accepted once they are in the message the session gets.
//!
//! The board's own questions send nothing to the agent: the held final result, the recovery of
//! a run, a notice, an approval, and a plan (see [`select`]). A card no run of the board works
//! is left alone. A run that cannot continue keeps its card as it is, says why once in the
//! card's history, and is tried again later.

use std::sync::Arc;
use std::time::Duration;

use crate::business::decisions::record::MessageView;
use crate::business::progress::answers::ProgressAnswer;
use crate::business::store::FileStore;
use crate::business::store::reader::ProjectSnapshot;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::server::store::refresh_index;

mod blocked;
mod card;
mod epic;
mod select;

use select::{Group, Target};

/// How long an answer to a running run is left for the session itself: a session that still
/// waits for its answer (`message wait`) takes it in, and nothing is interrupted.
pub(super) const RUNNING_GRACE: chrono::TimeDelta = chrono::TimeDelta::seconds(5);

/// What delivering the answers of one run did.
pub(super) enum Outcome {
    /// Nothing to do yet: the run starts, the session may still take the answer itself, or the
    /// card needs no run.
    Waiting,
    /// The answers are in the message the session got: typed into it, or in a run started.
    Given { resumed: bool },
    /// The run cannot continue now; the reason is for the person.
    Refused(String),
}

/// The answers as the first message of a run, or typed into the live session.
fn text_of(answers: &[ProgressAnswer]) -> String {
    super::plan_answers::answers_text(answers)
}

/// Says in the history of the first card of the group that its answers could not be given.
fn say_blocked(files: &FileStore, project: &ProjectId, group: &Group, reason: &str) {
    let Some(&card) = group.cards.first() else {
        return;
    };
    let listed: Vec<&str> = group.answers.iter().map(|a| a.id.as_str()).collect();
    let listed = listed.join(", ");
    files.note_board_history(
        project,
        card,
        &format!(
            "The answers to {listed} could not be given to the agent: {reason} The board will try again."
        ),
        &format!(
            "{listed} の回答をエージェントに渡せませんでした: {reason} しばらくしてからやり直します。"
        ),
        crate::clock::now(),
    );
}

/// Gives one run its answers, and accepts them once they are in the session's message. Whether
/// the files changed.
fn deliver(state: &AppState, project: &ProjectId, group: &Group) -> bool {
    let key = (project.to_string(), group.target.key());
    if blocked::cooling(&key) {
        return false;
    }
    let files = FileStore::open(&state.shared);
    // The sweep chose from an index that may be a moment old: read the files again first.
    let Some(group) = still_pending(&files, project, group) else {
        blocked::clear(&key);
        return false;
    };
    let group = &group;
    let ids: Vec<String> = group.answers.iter().map(|a| a.id.clone()).collect();
    let outcome = match &group.target {
        Target::Card(id) => card::deliver(state, project, *id, group),
        Target::Epic(epic) => epic::deliver(state, project, epic, group),
    };
    let outcome = match outcome {
        Outcome::Given { resumed } => accept(&files, project, group, &ids, resumed),
        other => other,
    };
    match outcome {
        Outcome::Waiting => false,
        Outcome::Given { .. } => {
            blocked::clear(&key);
            true
        }
        Outcome::Refused(reason) => {
            if blocked::remember(key, &ids) {
                say_blocked(&files, project, group, &reason);
                return true;
            }
            false
        }
    }
}

/// Accepts the answers that are in the session's message. A failure to record it is a refusal,
/// so the board waits instead of giving them again every two seconds.
fn accept(
    files: &FileStore,
    project: &ProjectId,
    group: &Group,
    ids: &[String],
    resumed: bool,
) -> Outcome {
    let now = crate::clock::now();
    if let Err(error) = files.accept_answers(project, ids, now) {
        return Outcome::Refused(format!(
            "The answers reached the session, but could not be marked as taken in ({error})."
        ));
    }
    if resumed {
        let answered: Vec<(String, chrono::DateTime<chrono::Utc>)> = group
            .answers
            .iter()
            .map(|a| (a.id.clone(), a.answered_at))
            .collect();
        for card in &group.cards {
            files.note_resumed_after_answers(project, *card, &answered, now);
        }
    }
    Outcome::Given { resumed }
}

/// The answers of the group no agent has accepted in the files now: a session that waited
/// (`message wait`) may have taken some in since the sweep read its index. `None` when nothing
/// is left to give.
fn still_pending(files: &FileStore, project: &ProjectId, group: &Group) -> Option<Group> {
    let answers: Vec<ProgressAnswer> = group
        .answers
        .iter()
        .filter(|answer| {
            matches!(
                files.message(project, &answer.id),
                Ok(MessageView::Question(q))
                    if q.reply.as_ref().is_some_and(|reply| reply.accepted_at.is_none())
            )
        })
        .cloned()
        .collect();
    (!answers.is_empty()).then(|| Group {
        target: group.target.clone(),
        answers,
        cards: group.cards.clone(),
    })
}

/// What the selection asks of the board's runs, read from the run database.
struct StoreRuns<'a> {
    state: &'a AppState,
    project: &'a ProjectId,
}

impl select::Runs for StoreRuns<'_> {
    fn is_recovery(&self, question: &str) -> bool {
        matches!(
            self.state
                .runtime
                .store
                .recovery_owner_of(self.project.as_str(), question),
            Ok(Some(_)) | Err(_)
        )
    }

    fn epic_run(&self, task: &crate::business::store::model::TaskView) -> Option<String> {
        use crate::server::runs::start::alone::{Standing, standing};
        let epic = task.epic_id.as_deref();
        let Ok(Standing::EpicRun(epic)) = standing(self.state, self.project, task.id, epic) else {
            return None;
        };
        let runs = self
            .state
            .runtime
            .store
            .epic_runs_of(self.project.as_str())
            .ok()?;
        runs.iter().any(|run| run.epic_id == epic).then_some(epic)
    }

    fn session_asked(
        &self,
        task: &crate::business::store::model::TaskView,
        asked_at: chrono::DateTime<chrono::Utc>,
    ) -> bool {
        // A connection records its activity at most every half minute.
        let since = asked_at - chrono::Duration::seconds(60);
        task.agent_id.as_deref().is_some_and(|agent| {
            FileStore::open(&self.state.shared).session_active_since(self.project, agent, since)
        })
    }

    fn card_run(&self, task_id: i64) -> bool {
        self.state
            .runtime
            .store
            .board_run_state(self.project.as_str(), task_id)
            .is_ok_and(|run| run.work_id.is_some())
    }
}

/// One pass over every project: give each run its answers.
fn sweep_once(state: &AppState) -> bool {
    let snapshots: Vec<(ProjectId, Arc<ProjectSnapshot>)> = {
        let index = state.index.read().unwrap_or_else(|e| e.into_inner());
        index
            .entries()
            .filter_map(|(id, entry)| entry.last_good().map(|view| (id.clone(), view.clone())))
            .collect()
    };
    let mut wrote = false;
    for (project, snapshot) in snapshots {
        let runs = StoreRuns {
            state,
            project: &project,
        };
        for group in select::pending_answers(&snapshot, &state.shared, &runs) {
            wrote |= deliver(state, &project, &group);
        }
    }
    wrote
}

/// Every two seconds, give the runs of cards and epics the answers to their questions.
pub(in crate::server) fn sweep_run_answers(state: &Arc<AppState>) {
    let state = state.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        loop {
            tick.tick().await;
            let pass = state.clone();
            if let Ok(true) = tokio::task::spawn_blocking(move || sweep_once(&pass)).await {
                refresh_index(&state);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business::decisions::record::QuestionKind;
    use crate::business::decisions::{AnswerItem, AskInput, AskQuestion};
    use crate::business::store::model::Choice;
    use crate::domain::{Actor, Assignee, NewTask};

    #[test]
    fn an_answer_taken_in_since_the_sweep_read_its_index_is_not_given_again() {
        let root = tempfile::tempdir().unwrap();
        let files = FileStore::open(&root.path().join("shared"));
        let now = crate::clock::now();
        let project = files.create_project("Alpha", now).unwrap().id;
        let card = files
            .create_task(
                &project,
                NewTask {
                    title: "Work".into(),
                    description:
                        "---\nacceptance:\n  - id: AC-1\n    text: Ok.\n    done: false\n---\n\nx"
                            .into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                now,
            )
            .unwrap()
            .id;
        let choice = |id: &str| Choice {
            id: id.into(),
            label: id.into(),
        };
        let asked = files
            .ask_questions(
                &project,
                AskInput {
                    held: false,
                    urgent: None,
                    kind: QuestionKind::Decision,
                    actor: Actor::Ai,
                    questions: ["Which?", "Which else?"]
                        .map(|body| AskQuestion {
                            body: body.into(),
                            choices: vec![choice("a"), choice("b")],
                            recommended_choice_id: None,
                            tasks: Vec::new(),
                            images: Vec::new(),
                        })
                        .into(),
                    tasks: vec![card],
                },
                now,
            )
            .unwrap();
        let items = asked
            .iter()
            .map(|q| AnswerItem {
                question_id: q.id.clone(),
                choice_id: Some("a".into()),
                text: None,
                images: Vec::new(),
            })
            .collect();
        files
            .answer_questions(
                &project,
                items,
                crate::business::decisions::record::AnswerVia::Ui,
                now,
            )
            .unwrap();
        let snapshot = files.snapshot(&project).unwrap();
        let answers =
            crate::business::progress::answers::unaccepted_answers(&snapshot, files.shared_dir());
        assert_eq!(answers.len(), 2);
        let group = Group {
            target: Target::Card(card),
            answers,
            cards: vec![card],
        };
        let all = still_pending(&files, &project, &group).unwrap();
        assert_eq!(all.answers.len(), 2);
        // A session that waited takes the first one in meanwhile.
        files
            .accept_answers(&project, &[asked[0].id.clone()], now)
            .unwrap();
        let left = still_pending(&files, &project, &group).unwrap();
        let ids: Vec<&str> = left.answers.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, [asked[1].id.as_str()]);
        files
            .accept_answers(&project, &[asked[1].id.clone()], now)
            .unwrap();
        assert!(still_pending(&files, &project, &group).is_none());
    }
}
