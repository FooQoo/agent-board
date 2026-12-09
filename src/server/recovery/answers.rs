//! What answering the board's recovery question does: "Resume with the same agent" and "Resume
//! with another agent" start the card's run again, "Stop here" leaves it stopped for good. The
//! answer is already recorded, so a start that is refused is told in the card's history and
//! leaves the question closed.
//!
//! The action of one answer runs once. The request that recorded the answer runs it; should that
//! never happen, the recovery sweep runs it after a while (see `ask`). While it runs, the sweep
//! raises no new question for the same stop, and when it ends it forgets only its own question.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::ask::{RESUME_PREFIX, RESUME_SAME, STOP};
use super::leave_stopped;
use crate::business::decisions::record::QuestionView;
use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::foundation::lang::Lang;
use crate::server::AppState;
use crate::server::runs::start::options::release_waiting_run;
use crate::server::runs::start::{Alone, Order, StartError, StartOptions, start_card_run_with};
use crate::system::{runs::RunOwner, store::WorkId};

/// The answers whose action runs now, by project and question.
static ACTING: Mutex<Option<HashSet<(String, String)>>> = Mutex::new(None);
/// How often a start that found the board busy is tried again, and the first wait between two
/// tries, which doubles each time.
const BUSY_RETRIES: u32 = 3;
pub(super) const BUSY_WAIT: Duration = Duration::from_millis(500);

/// Runs the action of each answered question that the board raised for a run.
pub(in crate::server) async fn run(
    state: &Arc<AppState>,
    project: &ProjectId,
    answered: &[QuestionView],
) {
    for question in answered {
        let Some(choice) = question
            .reply
            .as_ref()
            .and_then(|reply| reply.choice_id.clone())
        else {
            continue;
        };
        let (state, project, id) = (state.clone(), project.clone(), question.id.clone());
        let _ = tokio::task::spawn_blocking(move || act(&state, &project, &id, &choice)).await;
    }
}

/// Whether the action of the answer to `question` runs now.
pub(super) fn acting(project: &ProjectId, question: &str) -> bool {
    ACTING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|set| set.contains(&(project.as_str().to_owned(), question.to_owned())))
}

/// Marks the action of one answer as running, and unmarks it when dropped.
struct Acting((String, String));

impl Acting {
    /// `None` when the action of the same answer runs already.
    fn claim(project: &ProjectId, question: &str) -> Option<Acting> {
        let key = (project.as_str().to_owned(), question.to_owned());
        let claimed = ACTING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_with(HashSet::new)
            .insert(key.clone());
        // The guard is made only for a claim, and after the lock is let go: dropping it locks.
        claimed.then(|| Acting(key))
    }
}

impl Drop for Acting {
    fn drop(&mut self) {
        if let Some(set) = ACTING.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            set.remove(&self.0);
        }
    }
}

/// Does what `choice` says for the owner `question` was raised for, then forgets what the
/// ledger held for it: a resume starts with a fresh count. It does nothing when the action of
/// the same answer runs already, or ran already.
pub(super) fn act(state: &AppState, project: &ProjectId, question: &str, choice: &str) {
    let Some(_acting) = Acting::claim(project, question) else {
        return;
    };
    let store = &state.runtime.store;
    // The question is forgotten when its action ends, so an action that ran already finds no
    // owner here.
    let Ok(Some(owner)) = store.recovery_owner_of(project.as_str(), question) else {
        return;
    };
    let (key, epic) = match owner {
        RunOwner::Card(task_id) => (task_id, false),
        RunOwner::Epic(key) => (key, true),
        RunOwner::Request(_) => return,
    };
    let agent = match choice {
        STOP => {
            if epic {
                super::epic::stop(state, project, key);
            } else {
                stop(state, project, key);
            }
            None
        }
        RESUME_SAME => Some(None),
        other => other.strip_prefix(RESUME_PREFIX).map(Some),
    };
    if let Some(agent) = agent {
        if epic {
            super::epic::resume(state, project, key, agent);
        } else {
            resume(state, project, key, agent);
        }
    }
    let owner = if epic {
        RunOwner::Epic(key)
    } else {
        RunOwner::Card(key)
    };
    let _ = store.clear_recovery(project.as_str(), &owner);
    let _ = store.clear_raised_question(project.as_str(), &owner, question);
}

/// Runs `start`, and runs it again a few times while it fails only because the board is busy.
pub(super) fn retry_busy<T, E>(
    is_busy: impl Fn(&E) -> bool,
    wait: Duration,
    mut start: impl FnMut() -> Result<T, E>,
) -> Result<T, E> {
    let mut wait = wait;
    for _ in 0..BUSY_RETRIES {
        match start() {
            Err(error) if is_busy(&error) => {
                std::thread::sleep(wait);
                wait *= 2;
            }
            done => return done,
        }
    }
    start()
}

/// Whether a start failed only because the board was busy for a moment.
fn start_busy(error: &StartError) -> bool {
    matches!(error, StartError::Cli(CliError::DatabaseBusy))
}

/// Starts the card's run again, with the agent the person chose when it is another one.
fn resume(state: &AppState, project: &ProjectId, task_id: i64, agent: Option<&str>) {
    // The run that gave up waits as a queued one; it gives way to the new run.
    release_waiting_run(state, project, task_id);
    let options = StartOptions {
        queue_when_busy: true,
        order: Order::Ignore,
        agent,
        recovery: None,
        alone: Alone::Checked,
    };
    let started = retry_busy(start_busy, BUSY_WAIT, || {
        start_card_run_with(state, project, task_id, &options)
    });
    let Err(error) = started else {
        return;
    };
    let files = FileStore::open(&state.shared);
    files.note_board_history(
        project,
        task_id,
        &format!(
            "The run could not be resumed after the answer: {}",
            error.reason_in(Lang::En)
        ),
        &format!(
            "回答のあと、実行を再開できませんでした: {}",
            error.reason_in(Lang::Ja)
        ),
        crate::clock::now(),
    );
}

/// Leaves the run stopped: it counts as stopped by a person, so nothing resumes it again.
fn stop(state: &AppState, project: &ProjectId, task_id: i64) {
    let store = &state.runtime.store;
    if let Ok(run) = store.board_run_state(project.as_str(), task_id)
        && let Some(work) = run.work_id
    {
        leave_stopped(state, WorkId(work), run.state == "queued");
    }
    let files = FileStore::open(&state.shared);
    files.note_board_history(
        project,
        task_id,
        "A person chose to stop here, so the board does not resume the run again.",
        "人が、ここで止めると選んだため、ボードはこの実行を再開しません。",
        crate::clock::now(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_busy_start_is_tried_again_and_another_failure_is_not() {
        let mut tries = 0;
        let started: Result<(), CliError> = retry_busy(
            |e| matches!(e, CliError::DatabaseBusy),
            Duration::ZERO,
            || {
                tries += 1;
                if tries < 3 {
                    Err(CliError::DatabaseBusy)
                } else {
                    Ok(())
                }
            },
        );
        assert!(started.is_ok());
        assert_eq!(tries, 3);

        let mut tries = 0;
        let started: Result<(), CliError> = retry_busy(
            |e| matches!(e, CliError::DatabaseBusy),
            Duration::ZERO,
            || {
                tries += 1;
                Err(CliError::DatabaseBusy)
            },
        );
        assert!(matches!(started, Err(CliError::DatabaseBusy)));
        assert_eq!(
            tries,
            BUSY_RETRIES + 1,
            "the busy board is tried a bounded number of times"
        );

        let mut tries = 0;
        let started: Result<(), &str> = retry_busy(
            |_| false,
            Duration::ZERO,
            || {
                tries += 1;
                Err("refused")
            },
        );
        assert_eq!(started, Err("refused"));
        assert_eq!(tries, 1);
    }

    #[test]
    fn the_action_of_one_answer_runs_once_at_a_time() {
        let project = ProjectId::generate().unwrap();
        let first = Acting::claim(&project, "Q-9").unwrap();
        assert!(acting(&project, "Q-9"));
        assert!(Acting::claim(&project, "Q-9").is_none());
        assert!(!acting(&project, "Q-10"));
        drop(first);
        assert!(!acting(&project, "Q-9"));
        assert!(Acting::claim(&project, "Q-9").is_some());
    }
}
