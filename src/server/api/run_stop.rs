//! The route that stops a card's run: `POST …/tasks/{id}/run/stop`. The stop itself is a run
//! operation (`server::runs::stop`); this reads the request and writes the answer.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use super::parse_task_id;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::server::response::{
    json_response, refused, runtime_error, runtime_error_response, server_failed,
};
use crate::server::runs::stop::{StopError, StopResult};
use crate::server::store::{RequestFiles, parse_project_id};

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

/// Stops the active run of a card for the request `headers` came with (see
/// [`crate::server::runs::stop::stop_card_run`]); the error is the answer that says why not.
pub(crate) async fn stop_card_run(
    state: &Arc<AppState>,
    headers: &HeaderMap,
    project: &ProjectId,
    task_id: i64,
) -> Result<StopResult, Box<Response>> {
    let files = RequestFiles::of(state, headers);
    crate::server::runs::stop::stop_card_run(state, files, caller_of(headers), project, task_id)
        .await
        .map_err(|error| {
            Box::new(match error {
                StopError::Cli(error) => runtime_error_response(&error),
                StopError::Runtime(error) => runtime_error(error),
                StopError::Refused(reason) => refused(reason),
                StopError::Failed(reason) => server_failed(reason),
            })
        })
}

/// Stops the active run of a card that a request already recorded asked for (see
/// [`crate::server::runs::stop::stop_or_note`]): a failure is noted on the card, not answered.
pub(crate) async fn stop_card_run_or_note(
    state: &Arc<AppState>,
    headers: &HeaderMap,
    project: &ProjectId,
    task_id: i64,
) {
    let files = RequestFiles::of(state, headers);
    crate::server::runs::stop::stop_or_note(state, files, caller_of(headers), project, task_id)
        .await;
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
