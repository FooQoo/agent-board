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

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::business::progress::answers::ProgressAnswer;
use crate::business::store::FileStore;
use crate::business::store::reader::ProjectSnapshot;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::server::store::refresh_index;

mod card;
mod epic;
mod select;

use select::{Group, Target};

/// How long an answer to a running run is left for the session itself: a session that still
/// waits for its answer (`message wait`) takes it in, and nothing is interrupted.
pub(super) const RUNNING_GRACE: chrono::TimeDelta = chrono::TimeDelta::seconds(5);
/// How long the board waits before trying again to continue a run that could not continue.
const RETRY_AFTER: Duration = Duration::from_secs(30);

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

/// The runs that could not continue with their answers: the reason, when it was found, and
/// whether the card's history says it.
struct Blocked {
    reason: String,
    at: Instant,
    written: bool,
}

type BlockedMap = HashMap<(String, String), Blocked>;
static BLOCKED: Mutex<Option<BlockedMap>> = Mutex::new(None);

fn blocked<T>(f: impl FnOnce(&mut BlockedMap) -> T) -> T {
    let mut guard = BLOCKED.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(HashMap::new))
}

/// Whether the run was found unable to continue lately, so the board waits before it tries again.
fn cooling(key: &(String, String)) -> bool {
    blocked(|map| map.get(key).is_some_and(|b| b.at.elapsed() < RETRY_AFTER))
}

/// Remembers why the run cannot continue; whether this reason is new, so that it is written
/// into the history. The same reason found again is not written again.
fn remember(key: (String, String), reason: String) -> bool {
    blocked(|map| {
        let written = map
            .get(&key)
            .is_some_and(|b| b.written && b.reason == reason);
        map.insert(
            key,
            Blocked {
                reason,
                at: Instant::now(),
                written: true,
            },
        );
        !written
    })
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
    if cooling(&key) {
        return false;
    }
    let outcome = match &group.target {
        Target::Card(id) => card::deliver(state, project, *id, group),
        Target::Epic(epic) => epic::deliver(state, project, epic, group),
    };
    let files = FileStore::open(&state.shared);
    match outcome {
        Outcome::Waiting => false,
        Outcome::Given { resumed } => {
            blocked(|map| map.remove(&key));
            let ids: Vec<String> = group.answers.iter().map(|a| a.id.clone()).collect();
            let now = crate::clock::now();
            let _ = files.accept_answers(project, &ids, now);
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
            true
        }
        Outcome::Refused(reason) => {
            if remember(key, reason.clone()) {
                say_blocked(&files, project, group, &reason);
                return true;
            }
            false
        }
    }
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

    #[test]
    fn the_same_reason_is_written_once() {
        let key = ("p".to_owned(), "card:900".to_owned());
        assert!(remember(key.clone(), "No tool.".into()));
        assert!(!remember(key.clone(), "No tool.".into()));
        // Another reason is news again.
        assert!(remember(key.clone(), "Usage limit.".into()));
        assert!(cooling(&key));
        blocked(|map| map.remove(&key));
        assert!(!cooling(&key));
    }
}
