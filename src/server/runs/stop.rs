//! Stopping a run: the run of a card a person stops, and the run of an epic or a request (its
//! owner). Only the board page and an approved orchestrator reach a stop (the write guard
//! refuses a call without the page's token), so an agent or a connected session cannot stop a
//! run.
//!
//! Every stop goes through `RuntimeHost::end_run` (see `system::cleanup`), like every other end
//! of a run. The order matters for a card's history. The stop is recorded first, so the end of
//! the process is read as a stop and never retried; the card goes to Paused with its one entry
//! next, so the revoked connection of the run finds nothing left to pause; the process is
//! stopped last. A run that waits to start is closed at once, and keeps the time and the fact of
//! the stop like a running one.

use std::sync::Arc;
use std::time::Duration;

use crate::business::store::FileStore;
use crate::business::store::model::TaskView;
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::server::AppState;
use crate::server::store::{RequestFiles, refresh_index, with_files};
use crate::system::cleanup::{Ended, RunEnd};
use crate::system::{runs::BoardRunState, runs::RunOwner, store::RuntimeError, store::WorkId};

/// How long a stop waits for the worker to confirm that the process left.
const CONFIRM_WAIT: Duration = Duration::from_secs(10);

/// What a stop did: whether a run was stopped, the card, and the run as it stands.
pub(crate) struct StopResult {
    pub stopped: bool,
    pub task: TaskView,
    pub run: BoardRunState,
}

/// Why a card's run was not stopped.
#[derive(Debug)]
pub(crate) enum StopError {
    Cli(CliError),
    Runtime(RuntimeError),
    /// The run did not end yet; stopping it again may help. The reason is for the person.
    Refused(&'static str),
    /// The blocking thread of the stop failed.
    Failed(String),
}

impl std::fmt::Display for StopError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StopError::Cli(error) => error.fmt(f),
            StopError::Runtime(error) => error.fmt(f),
            StopError::Refused(reason) => f.write_str(reason),
            StopError::Failed(reason) => f.write_str(reason),
        }
    }
}

/// Log a stop that a recorded answer or change asked for and that failed, and note it on the
/// card in the card's language.
fn note_stop_failure(files: &FileStore, project: &ProjectId, task_id: i64, error: &StopError) {
    eprintln!(
        "run stop: card #{task_id} of project {} was not stopped: {error}",
        project.as_str()
    );
    files.note_board_history(
        project,
        task_id,
        &format!("The board could not stop the run as asked: {error}. Stop it from the card."),
        &format!("頼まれたとおりに実行を止められませんでした: {error}。カードから止めてください。"),
        crate::clock::now(),
    );
}

/// Stop a card's run that a request already recorded asked for: an answer that stops a held
/// final result, a notice's "Stop", or a change of the card's agent. Nothing answers a failure
/// back to that request, so the failure is logged and noted on the card, where the person sees
/// that the run goes on and can stop it again.
pub(crate) async fn stop_or_note(
    state: &Arc<AppState>,
    files: RequestFiles,
    caller: &str,
    project: &ProjectId,
    task_id: i64,
) {
    let Err(error) = stop_card_run(state, files, caller, project, task_id).await else {
        return;
    };
    note_stop_failure(&FileStore::open(&state.shared), project, task_id, &error);
    refresh_index(state);
}

/// Stop the active run of a card, as `files` (the request: its language and whether an
/// orchestrator made it) says. `caller` names who asked, for the server log. A card with no
/// active run is left as it is.
pub(crate) async fn stop_card_run(
    state: &Arc<AppState>,
    files: RequestFiles,
    caller: &str,
    project: &ProjectId,
    task_id: i64,
) -> Result<StopResult, StopError> {
    eprintln!(
        "run stop: card #{task_id} of project {} stopped by {caller}",
        project.as_str(),
    );
    // A person stopped the card: what the board counted against it starts over.
    crate::server::recovery::person_acted(state, project, task_id);
    let read = |state: &Arc<AppState>, project: &ProjectId| {
        let project = project.clone();
        let state = state.clone();
        async move {
            with_files(&state, move |store| {
                crate::system::runs::state::view::task(&store, &project, task_id)
            })
            .await
        }
    };
    let task = read(state, project).await.map_err(StopError::Cli)?;
    let run_of = || {
        state
            .runtime
            .store
            .board_run_state(project.as_str(), task_id)
            .map_err(StopError::Runtime)
    };
    let run = run_of()?;
    let (true, Some(work)) = (run.state == "queued" || run.state == "running", run.work_id) else {
        return Ok(StopResult {
            stopped: false,
            task,
            run,
        });
    };
    // One end for both: a run that waits for a free slot holds no process and is closed at
    // once; a running one has its stop recorded, its card paused, and its process stopped, and
    // the worker confirms the end, which is waited for so the answer shows the run as it stands.
    let ended = {
        let state = state.clone();
        let project = project.clone();
        tokio::task::spawn_blocking(move || {
            let mut paused = Ok(false);
            let pause = || {
                paused = files
                    .run(|store| store.stop_run_by_person(&project, task_id, crate::clock::now()));
            };
            let ended = state.runtime.end_run_and_wait(
                &FileStore::open(&state.shared),
                WorkId(work),
                RunEnd::Stopped,
                Some(pause),
                CONFIRM_WAIT,
            );
            (ended, paused)
        })
        .await
        .map_err(|e| StopError::Failed(e.to_string()))?
    };
    let (ended, paused) = ended;
    if paused.map_err(StopError::Cli)? {
        refresh_index(state);
    }
    match ended.map_err(StopError::Runtime)? {
        Ended::Starting => {
            return Err(StopError::Refused(
                "The run is still starting; stop it again in a moment.",
            ));
        }
        Ended::Alive => {
            return Err(StopError::Refused(
                "The run did not leave after it was interrupted; stop it again.",
            ));
        }
        Ended::Released | Ended::Stopping => {}
    }
    let task = read(state, project).await.map_err(StopError::Cli)?;
    Ok(StopResult {
        stopped: true,
        task,
        run: run_of()?,
    })
}

/// Stops the active run of an owner (an epic or a request): a run that waits to start is
/// canceled, a live one is interrupted and its end is read as a stop, and one that is not going
/// changes nothing. Whether a run was stopped; the error is the reason it could not be.
pub(crate) fn stop_owner_run(
    state: &AppState,
    project: &ProjectId,
    owner: &RunOwner,
) -> Result<bool, String> {
    let run = state
        .runtime
        .store
        .board_run_state_of(project.as_str(), owner)
        .map_err(|e| e.to_string())?;
    match (run.state, run.work_id) {
        ("queued", Some(work)) => {
            let files = FileStore::open(&state.shared);
            match state
                .runtime
                .end_run(&files, WorkId(work), RunEnd::Stopped)
                .map_err(|e| e.to_string())?
            {
                Ended::Released => Ok(true),
                _ => Err("The run is still starting; stop it again in a moment.".to_owned()),
            }
        }
        ("running", _) => {
            if stop_active(state, project, owner) {
                Ok(true)
            } else {
                Err("The run did not leave after it was interrupted; stop it again.".to_owned())
            }
        }
        _ => Ok(false),
    }
}

/// Stops the live process of the owner's active run. The stop is recorded first, so its end is
/// read as a stop; returns whether the run no longer holds a slot.
pub(crate) fn stop_active(state: &AppState, project: &ProjectId, owner: &RunOwner) -> bool {
    let store = &state.runtime.store;
    let Ok(session) = store.board_run_session_of(project.as_str(), owner, None) else {
        return false;
    };
    let Some(session) = session else {
        return true;
    };
    let files = FileStore::open(&state.shared);
    matches!(
        state.runtime.end_run_and_wait(
            &files,
            WorkId(session.work_id),
            RunEnd::Stopped,
            None::<fn()>,
            CONFIRM_WAIT,
        ),
        Ok(Ended::Released)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Actor, Assignee, NewTask};

    #[test]
    fn a_stop_that_failed_after_the_answer_is_noted_on_the_card() {
        let root = tempfile::tempdir().unwrap();
        let files = FileStore::open(&root.path().join("shared"));
        let project = files
            .create_project("Stops", crate::clock::now())
            .unwrap()
            .id;
        let task = files
            .create_task(
                &project,
                NewTask {
                    title: "Work".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\nEnglish body.".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                crate::clock::now(),
            )
            .unwrap();
        note_stop_failure(
            &files,
            &project,
            task.id,
            &StopError::Refused("The run is still starting; stop it again in a moment."),
        );
        let last = files
            .task(&project, task.id)
            .unwrap()
            .history
            .pop()
            .unwrap();
        assert!(
            last.reason.starts_with(
                "The board could not stop the run as asked: The run is still starting"
            ),
            "{}",
            last.reason
        );
    }
}
