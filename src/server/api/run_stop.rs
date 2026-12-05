//! Stopping the run a person started from a card: `POST …/tasks/{id}/run/stop`, and the same
//! stop from the request route. Only the board page calls it (the write guard refuses a call
//! without the page's token), so an agent or a connected session cannot stop a run.
//!
//! The stop goes through `RuntimeHost::end_run` (see `runtime::run_end`), like every other end
//! of a run. The order matters for the history. The stop is recorded first, so the end of the
//! process is read as a stop and never retried; the card goes to Paused with its one entry next,
//! so the revoked connection of the run finds nothing left to pause; the process is stopped
//! last. A run that waits to start is closed at once, and keeps the time and the fact of the stop
//! like a running one.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use super::parse_task_id;
use crate::domain::ProjectId;
use crate::file_store::FileStore;
use crate::file_store::model::TaskView;
use crate::runtime::run_end::{Ended, RunEnd};
use crate::runtime::{BoardRunState, WorkId};
use crate::server::AppState;
use crate::server::response::{
    json_response, refused, runtime_error, runtime_error_response, server_failed,
};
use crate::server::store::{RequestFiles, parse_project_id, refresh_index, with_files};

/// How long a stop waits for the worker to confirm that the process left.
const CONFIRM_WAIT: Duration = Duration::from_secs(10);

/// What a stop did: whether a run was stopped, the card, and the run as it stands.
pub(crate) struct StopResult {
    pub stopped: bool,
    pub task: TaskView,
    pub run: BoardRunState,
}

/// `POST /api/projects/{project}/tasks/{id}/run/stop`.
pub(super) async fn stop_board_run(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_id)): Path<(String, String)>,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let task_id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    match stop_card_run(&state, &headers, &project, task_id).await {
        Ok(result) => json_response(
            StatusCode::OK,
            &serde_json::json!({
                "stopped": result.stopped,
                "task": result.task,
                "run": result.run,
            }),
        ),
        Err(response) => *response,
    }
}

/// Who asked for a stop, for the server log: an approved orchestrator names itself with its
/// header; every other caller reached here through the board page.
fn caller_of(headers: &HeaderMap) -> &'static str {
    if headers.contains_key(super::orchestrator_scope::HEADER) {
        "an orchestrator chat"
    } else {
        "the screen or API"
    }
}

/// Stop the active run of a card. A card with no active run is left as it is.
pub(crate) async fn stop_card_run(
    state: &Arc<AppState>,
    headers: &HeaderMap,
    project: &ProjectId,
    task_id: i64,
) -> Result<StopResult, Box<Response>> {
    eprintln!(
        "run stop: card #{task_id} of project {} stopped by {}",
        project.as_str(),
        caller_of(headers)
    );
    // A person stopped the card: what the board counted against it starts over.
    crate::server::recovery::person_acted(state, project, task_id);
    let read = |state: &Arc<AppState>, project: &ProjectId| {
        let project = project.clone();
        let state = state.clone();
        async move {
            with_files(&state, move |store| {
                crate::runtime::run_state::view::task(&store, &project, task_id)
            })
            .await
        }
    };
    let task = read(state, project)
        .await
        .map_err(|e| Box::new(runtime_error_response(&e)))?;
    let run_of = || {
        state
            .runtime
            .store
            .board_run_state(project.as_str(), task_id)
            .map_err(|e| Box::new(runtime_error(e)))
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
    let files = RequestFiles::of(state, headers);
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
        .map_err(|e| Box::new(server_failed(e)))?
    };
    let (ended, paused) = ended;
    if paused.map_err(|e| Box::new(runtime_error_response(&e)))? {
        refresh_index(state);
    }
    match ended.map_err(|e| Box::new(runtime_error(e)))? {
        Ended::Starting => {
            return Err(Box::new(refused(
                "The run is still starting; stop it again in a moment.",
            )));
        }
        Ended::Alive => {
            return Err(Box::new(refused(
                "The run did not leave after it was interrupted; stop it again.",
            )));
        }
        Ended::Released | Ended::Stopping => {}
    }
    let task = read(state, project)
        .await
        .map_err(|e| Box::new(runtime_error_response(&e)))?;
    Ok(StopResult {
        stopped: true,
        task,
        run: run_of()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caller_is_named_by_the_orchestrator_header() {
        let mut headers = HeaderMap::new();
        assert_eq!(caller_of(&headers), "the screen or API");
        headers.insert(
            super::super::orchestrator_scope::HEADER,
            "secret".parse().unwrap(),
        );
        assert_eq!(caller_of(&headers), "an orchestrator chat");
    }
}
