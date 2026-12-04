//! The worktree limit and each project's worktree setup:
//! `GET`/`PUT /api/runtime/worktree-settings` and `GET`/`PUT /api/projects/{project}/worktree-settings`.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use serde::Deserialize;

use crate::runtime::worktree::ProjectWorktreeSettings;
use crate::server::AppState;
use crate::server::response::runtime_error;
use crate::server::response::runtime_error_response;
use crate::server::store::parse_project_id;

pub(super) fn routes() -> Router<Arc<AppState>> {
    use axum::routing::get;
    Router::new()
        .route(
            "/api/runtime/worktree-settings",
            get(limit).put(update_limit),
        )
        .route(
            "/api/projects/{project_id}/worktree-settings",
            get(project).put(update_project),
        )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LimitBody {
    /// A positive number, or `null` for the default: no limit.
    max_worktrees: Option<i64>,
}

fn limit_json(state: &AppState) -> Result<serde_json::Value, crate::runtime::RuntimeError> {
    // With no limit set, the default, both are `null`.
    let configured = state.runtime.store.worktree_limit()?;
    Ok(serde_json::json!({ "maxWorktrees": configured, "effectiveMaxWorktrees": configured }))
}

async fn limit(State(state): State<Arc<AppState>>) -> Response {
    match limit_json(&state) {
        Ok(body) => Json(body).into_response(),
        Err(e) => runtime_error(e),
    }
}

async fn update_limit(State(state): State<Arc<AppState>>, Json(body): Json<LimitBody>) -> Response {
    if let Err(e) = state.runtime.store.set_worktree_limit(body.max_worktrees) {
        return runtime_error(e);
    }
    state.runtime.notify("settings_updated", None, None);
    match limit_json(&state) {
        Ok(body) => Json(body).into_response(),
        Err(e) => runtime_error(e),
    }
}

async fn project(State(state): State<Arc<AppState>>, Path(raw_project): Path<String>) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    match state
        .runtime
        .store
        .worktree_project_settings(project.as_str())
    {
        Ok(settings) => Json(settings).into_response(),
        Err(e) => runtime_error(e),
    }
}

async fn update_project(
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
    Json(body): Json<ProjectWorktreeSettings>,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    match state
        .runtime
        .store
        .set_worktree_project_settings(project.as_str(), &body)
    {
        Ok(()) => Json(body).into_response(),
        Err(e) => runtime_error(e),
    }
}
