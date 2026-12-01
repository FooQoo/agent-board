//! A card's git worktree as the board shows it, and the person's way to remove it:
//!
//! - `GET /api/runtime/worktrees`: every worktree row, and the folders under the worktrees root that
//!   no row names (reported, never deleted).
//! - `GET /api/projects/{project}/tasks/{id}/worktree`: the card's worktree and what removing it
//!   would lose.
//! - `POST /api/projects/{project}/tasks/{id}/worktree/remove`: removes it. Without
//!   `discardChanges` it refuses a worktree that holds unsaved work and says what; with it, a
//!   person who has seen that list discards the uncommitted changes. Commits that are not
//!   published stay on the branch either way.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use super::parse_task_id;
use super::runtime::runtime_error;
use crate::file_store::FileStore;
use crate::runtime::RuntimeError;
use crate::runtime::worktree::{Mode, State as WorktreeState, WorktreeError};
use crate::server::AppState;
use crate::server::response::runtime_error_response;
use crate::server::store::parse_project_id;

pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/runtime/worktrees", get(list))
        .route("/api/projects/{project_id}/tasks/{id}/worktree", get(show))
        .route(
            "/api/projects/{project_id}/tasks/{id}/worktree/remove",
            post(remove),
        )
}

fn blocking_failed(error: tokio::task::JoinError) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({ "error": error.to_string() })),
    )
        .into_response()
}

async fn list(State(state): State<Arc<AppState>>) -> Response {
    let found = tokio::task::spawn_blocking(move || {
        let worktrees = state.runtime.store.worktrees()?;
        let orphans = state
            .runtime
            .worktrees
            .orphans()
            .map_err(|e| RuntimeError::Io(std::io::Error::other(e.to_string())))?;
        Ok::<_, RuntimeError>(serde_json::json!({ "worktrees": worktrees, "orphans": orphans }))
    })
    .await;
    match found {
        Ok(Ok(body)) => Json(body).into_response(),
        Ok(Err(e)) => runtime_error(e),
        Err(e) => blocking_failed(e),
    }
}

async fn show(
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
    let found = tokio::task::spawn_blocking(move || {
        let row = state.runtime.store.worktree_of(project.as_str(), task_id)?;
        let inspection = match &row {
            Some(row) if row.mode == Mode::Worktree && row.state != WorktreeState::Removed => state
                .runtime
                .worktrees
                .inspect(project.as_str(), task_id)
                .ok(),
            _ => None,
        };
        Ok::<_, RuntimeError>(serde_json::json!({ "worktree": row, "inspection": inspection }))
    })
    .await;
    match found {
        Ok(Ok(body)) => Json(body).into_response(),
        Ok(Err(e)) => runtime_error(e),
        Err(e) => blocking_failed(e),
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RemoveBody {
    discard_changes: bool,
}

async fn remove(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_id)): Path<(String, String)>,
    body: Option<Json<RemoveBody>>,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let task_id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    let discard = body.is_some_and(|Json(body)| body.discard_changes);
    let done = tokio::task::spawn_blocking(move || {
        let manager = &state.runtime.worktrees;
        let Some(row) = state.runtime.store.worktree_of(project.as_str(), task_id)? else {
            return Err(WorktreeError::Store(RuntimeError::NotFound("worktree")));
        };
        if row.state == WorktreeState::InUse {
            return Err(WorktreeError::Refused("a run is using it".to_owned()));
        }
        if discard {
            manager.discard(project.as_str(), task_id)?;
        } else {
            manager.remove(project.as_str(), task_id)?;
        }
        let files = FileStore::open(&state.shared);
        let _ = files.unbind_worktree(&row.path);
        state.runtime.notify("worktree_removed", None, None);
        Ok(())
    })
    .await;
    match done {
        Ok(Ok(())) => Json(serde_json::json!({ "removed": true })).into_response(),
        Ok(Err(WorktreeError::Store(e))) => runtime_error(e),
        Ok(Err(e)) => {
            // The confirmation shows what a removal would lose from the card's worktree read.
            (
                StatusCode::CONFLICT,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
                .into_response()
        }
        Err(e) => blocking_failed(e),
    }
}
