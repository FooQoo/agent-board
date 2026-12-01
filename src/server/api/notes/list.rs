//! The notes in a card's inbox: the requests sent to the card, with their delivery.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;

use crate::server::AppState;
use crate::server::api::parse_task_id;
use crate::server::response::{json_response, runtime_error_response};
use crate::server::store::{parse_project_id, with_files};

/// `GET …/tasks/{id}/notes`: the card's notes, oldest first, with their delivery state, way
/// and times, and the names of its images. Read-only.
pub(in crate::server::api) async fn list_task_notes(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_id)): Path<(String, String)>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    match with_files(&state, move |store| {
        // Each note also names its images, which `GET …/messages/{id}/attachments/{name}` serves.
        let notes: Vec<serde_json::Value> = store
            .card_notes(&project_id, id)?
            .into_iter()
            .map(|note| {
                let images = store.message_image_names(&project_id, &note.id);
                let mut value = serde_json::json!(note);
                value["images"] = images.into();
                value
            })
            .collect();
        Ok(notes)
    })
    .await
    {
        Ok(notes) => json_response(
            StatusCode::OK,
            &serde_json::json!({"taskId": id, "notes": notes}),
        ),
        Err(error) => runtime_error_response(&error),
    }
}
