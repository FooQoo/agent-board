//! The notes in a card's inbox: the requests sent to the card, with their delivery.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;

use crate::server::AppState;
use crate::server::api::parse_task_id;
use crate::server::response::{agpj_error_response, json_response};
use crate::server::store::{parse_project_id, with_files};

/// `GET …/tasks/{id}/notes`: the card's notes, oldest first, with their delivery state, way
/// and times. Read-only.
pub(in crate::server::api) async fn list_task_notes(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_id)): Path<(String, String)>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return agpj_error_response(&error),
    };
    let id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    match with_files(&state, move |store| store.card_notes(&project_id, id)).await {
        Ok(notes) => json_response(
            StatusCode::OK,
            &serde_json::json!({"taskId": id, "notes": notes}),
        ),
        Err(error) => agpj_error_response(&error),
    }
}
