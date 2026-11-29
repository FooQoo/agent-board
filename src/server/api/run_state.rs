//! The state of a card's latest board run, as the card's detail reads it.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::response::{IntoResponse, Response};

use super::parse_task_id;
use super::rap::rap_error;
use crate::server::AppState;
use crate::server::response::agpj_error_response;
use crate::server::store::parse_project_id;

/// The state of the latest run started from the board for a task: `none`, `queued`,
/// `running`, or `ended` with its exit code and any permission denials.
pub(super) async fn board_task_run_state(
    State(state): State<Arc<AppState>>,
    AxumPath((raw_project, raw_id)): AxumPath<(String, String)>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return agpj_error_response(&error),
    };
    let task_id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    match state
        .rap
        .store
        .board_run_state(project_id.as_str(), task_id)
    {
        Ok(run) => Json(run).into_response(),
        Err(error) => rap_error(error),
    }
}
