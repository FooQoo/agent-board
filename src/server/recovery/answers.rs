//! What answering the board's recovery question does: "Resume with the same agent" and "Resume
//! with another agent" start the card's run again, "Stop here" leaves it stopped for good. The
//! answer is already recorded, so a start that is refused is told in the card's history and
//! leaves the question closed.

use std::sync::Arc;

use super::ask::{RESUME_PREFIX, RESUME_SAME, STOP};
use crate::domain::ProjectId;
use crate::file_store::FileStore;
use crate::file_store::qa::QuestionView;
use crate::runtime::{RunOwner, WorkId};
use crate::server::AppState;
use crate::server::api::board_run_start::options::release_waiting_run;
use crate::server::api::board_run_start::{Order, StartError, StartOptions, start_card_run_with};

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

/// Does what `choice` says for the owner `question` was raised for, then forgets what the
/// ledger held for it: a resume starts with a fresh count.
fn act(state: &AppState, project: &ProjectId, question: &str, choice: &str) {
    let store = &state.runtime.store;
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
    let _ = store.clear_raised(project.as_str(), &owner);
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
    };
    let reason = match start_card_run_with(state, project, task_id, &options) {
        Ok(_) => return,
        Err(StartError::Refused { reason, .. }) => reason,
        Err(StartError::Cli(error)) => error.to_string(),
        Err(StartError::Runtime(error)) => error.to_string(),
    };
    let files = FileStore::open(&state.shared);
    let _ = files.add_localized_history(
        project,
        task_id,
        &format!("The run could not be resumed after the answer: {reason}"),
        &format!("回答のあと、実行を再開できませんでした: {reason}"),
        crate::clock::now(),
    );
}

/// Leaves the run stopped: it counts as stopped by a person, so nothing resumes it again.
fn stop(state: &AppState, project: &ProjectId, task_id: i64) {
    let store = &state.runtime.store;
    if let Ok(run) = store.board_run_state(project.as_str(), task_id)
        && let Some(work) = run.work_id
    {
        let _ = store.request_board_run_stop(WorkId(work), chrono::Utc::now().timestamp());
        if run.state == "queued" {
            let _ = store.cancel_failed_board_run(work);
        }
    }
    let files = FileStore::open(&state.shared);
    let _ = files.add_localized_history(
        project,
        task_id,
        "A person chose to stop here, so the board does not resume the run again.",
        "人が、ここで止めると選んだため、ボードはこの実行を再開しません。",
        crate::clock::now(),
    );
}
