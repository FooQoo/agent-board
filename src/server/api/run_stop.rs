//! Stopping the run a person started from a card: `POST …/tasks/{id}/run/stop`, and the same
//! stop from the request route. Only the board page calls it (the write guard refuses a call
//! without the page's token), so an agent or a connected session cannot stop a run.
//!
//! The order matters for the history. The stop is recorded first, so the end of the process is
//! read as a stop and never retried; the card goes to Paused with its one entry next, so the
//! revoked connection of the run finds nothing left to pause; the process is stopped last.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use super::parse_task_id;
use super::runtime::{now_secs, runtime_error};
use crate::domain::ProjectId;
use crate::file_store::model::TaskView;
use crate::runtime::scheduler::process::STOP_GRACE;
use crate::runtime::scheduler::stop_run;
use crate::runtime::{BoardRunState, WorkId};
use crate::server::AppState;
use crate::server::response::{json_response, runtime_error_response};
use crate::server::store::{parse_project_id, refresh_index, with_files, with_request_files};

/// What a stop did: whether a run was stopped, the card, and the run as it stands.
pub(crate) struct StopResult {
    pub stopped: bool,
    pub task: TaskView,
    pub run: BoardRunState,
}

fn conflict(reason: &str) -> Response {
    json_response(
        StatusCode::CONFLICT,
        &serde_json::json!({ "error": reason }),
    )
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
        async move { with_files(&state, move |store| store.task(&project, task_id)).await }
    };
    let task = read(state, project)
        .await
        .map_err(|e| Box::new(runtime_error_response(&e)))?;
    let session = state
        .runtime
        .store
        .board_run_session(project.as_str(), task_id, None)
        .map_err(|e| Box::new(runtime_error(e)))?;
    let run_of = || {
        state
            .runtime
            .store
            .board_run_state(project.as_str(), task_id)
            .map_err(|e| Box::new(runtime_error(e)))
    };
    let Some(session) = session else {
        // A run that waits for a free slot holds no process: stopping it cancels the run.
        let queued = run_of()?;
        if queued.state == "queued"
            && let Some(work) = queued.work_id
        {
            state
                .runtime
                .store
                .cancel_failed_board_run(work)
                .map_err(|e| Box::new(runtime_error(e)))?;
            state
                .runtime
                .notify("run_stopped", Some(WorkId(work)), None);
            return Ok(StopResult {
                stopped: true,
                task,
                run: run_of()?,
            });
        }
        return Ok(StopResult {
            stopped: false,
            task,
            run: run_of()?,
        });
    };
    let (Some(pid), Some(fingerprint)) = (session.pid, session.fingerprint.clone()) else {
        return Err(Box::new(conflict(
            "The run is still starting; stop it again in a moment.",
        )));
    };
    let work = WorkId(session.work_id);
    state
        .runtime
        .store
        .request_board_run_stop(work, now_secs())
        .map_err(|e| Box::new(runtime_error(e)))?;
    let paused = {
        let project = project.clone();
        with_request_files(state, headers, move |store| {
            store.stop_run_by_person(&project, task_id, crate::clock::now())
        })
        .await
        .map_err(|e| Box::new(runtime_error_response(&e)))?
    };
    if paused {
        refresh_index(state);
    }
    let runtime = state.runtime.clone();
    let gone = tokio::task::spawn_blocking(move || {
        stop_run(&runtime.live, work.0, pid, &fingerprint, STOP_GRACE)
    })
    .await
    .unwrap_or(false);
    if !gone {
        return Err(Box::new(conflict(
            "The run did not leave after it was interrupted; stop it again.",
        )));
    }
    state.runtime.notify("run_stopped", Some(work), None);
    // The worker confirms the end on its next turn; wait for it so the answer shows the run
    // as it stands.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut run = run_of()?;
    while run.state == "running" && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(100)).await;
        run = run_of()?;
    }
    let task = read(state, project)
        .await
        .map_err(|e| Box::new(runtime_error_response(&e)))?;
    Ok(StopResult {
        stopped: true,
        task,
        run,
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
