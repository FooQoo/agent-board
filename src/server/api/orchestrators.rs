//! Orchestrator routes: a person approves or denies a chat's request on the phone or the PC,
//! lists the approved chats, and ends one. They sit behind the same guards as every other
//! write, and read no connection secret: an orchestrator cannot approve itself.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use serde_json::json;

use crate::business::store::{ApprovedRequest, ApprovedVia};
use crate::clock::{Clock, SystemClock};
use crate::server::AppState;
use crate::server::response::{error_response, json_response, runtime_error_response};
use crate::server::store::{parse_project_id, refresh_index, with_request_files};

/// The orchestrator routes every entrance serves; `via` is the entrance the router belongs to.
pub(super) fn routes(via: ApprovedVia) -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/projects/{project_id}/orchestrators",
            get(list_orchestrators),
        )
        .route(
            "/api/projects/{project_id}/orchestrators/requests",
            get(list_requests),
        )
        .route(
            "/api/projects/{project_id}/orchestrators/{connection_id}",
            axum::routing::delete(revoke_orchestrator),
        )
        .route(
            "/api/projects/{project_id}/orchestrators/requests/{question_id}/approve",
            post(approve_request),
        )
        .route(
            "/api/projects/{project_id}/orchestrators/requests/{question_id}/deny",
            post(deny_request),
        )
        .layer(Extension(via))
}

macro_rules! project_of {
    ($raw:expr) => {
        match parse_project_id(&$raw) {
            Ok(id) => id,
            Err(error) => return runtime_error_response(&error),
        }
    };
}

/// `GET .../orchestrators`
async fn list_orchestrators(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
) -> Response {
    let project = project_of!(raw_project);
    match with_request_files(&state, &headers, move |files| {
        files.orchestrator_connections(&project)
    })
    .await
    {
        Ok(found) => json_response(StatusCode::OK, &json!({"orchestrators": found})),
        Err(error) => runtime_error_response(&error),
    }
}

/// `GET .../orchestrators/requests`: the requests that wait for a person. A request the board
/// turned away, withdrew, or let expire is never shown, so a session the board started never
/// reaches the screen.
async fn list_requests(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
) -> Response {
    let project = project_of!(raw_project);
    let now = SystemClock.now();
    let found = with_request_files(&state, &headers, move |files| {
        files.approval_requests(&project)
    })
    .await;
    match found {
        Ok(questions) => {
            let shown: Vec<_> = questions
                .iter()
                .filter(|q| q.approval_pending(now))
                .filter_map(|q| {
                    let a = q.approval.as_ref().filter(|a| a.refused.is_none())?;
                    Some(json!({
                        "id": q.id,
                        "kind": a.kind,
                        "taskId": a.report.as_ref().map(|r| r.task_id),
                        "tool": a.tool,
                        "workingFolder": a.working_folder,
                        "sessionLabel": a.session_label,
                        "phrase": a.phrase,
                        "createdAt": crate::clock::format_utc(q.created_at),
                        "expiresAt": crate::clock::format_utc(
                            q.created_at + chrono::Duration::seconds(crate::business::decisions::record::APPROVAL_LIFETIME_SECONDS)
                        ),
                    }))
                })
                .collect();
            json_response(StatusCode::OK, &json!({"requests": shown}))
        }
        Err(error) => runtime_error_response(&error),
    }
}

/// `POST .../orchestrators/requests/{question_id}/approve`
async fn approve_request(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Extension(via): Extension<ApprovedVia>,
    Path((raw_project, question_id)): Path<(String, String)>,
) -> Response {
    let project = project_of!(raw_project);
    let saved = with_request_files(&state, &headers, move |files| {
        let shared = files.shared_dir().to_path_buf();
        files.approve_request(
            &project,
            &question_id,
            via,
            SystemClock.now(),
            &|processes| crate::system::runs::runs_board_work(&shared, processes),
        )
    })
    .await;
    match saved {
        Ok(ApprovedRequest::Orchestrator(connection)) => {
            refresh_index(&state);
            json_response(StatusCode::OK, &json!({"orchestrator": connection}))
        }
        Ok(ApprovedRequest::Report { task_id }) => {
            refresh_index(&state);
            json_response(StatusCode::OK, &json!({"report": {"taskId": task_id}}))
        }
        Err(error) => runtime_error_response(&error),
    }
}

/// `POST .../orchestrators/requests/{question_id}/deny`
async fn deny_request(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, question_id)): Path<(String, String)>,
) -> Response {
    let project = project_of!(raw_project);
    let saved = with_request_files(&state, &headers, move |files| {
        files.deny_orchestrator(&project, &question_id, SystemClock.now())
    })
    .await;
    match saved {
        Ok(()) => {
            refresh_index(&state);
            json_response(StatusCode::OK, &json!({"denied": true}))
        }
        Err(error) => runtime_error_response(&error),
    }
}

/// `DELETE .../orchestrators/{connection_id}`
async fn revoke_orchestrator(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, connection_id)): Path<(String, String)>,
) -> Response {
    let project = project_of!(raw_project);
    let saved = with_request_files(&state, &headers, move |files| {
        files.revoke_orchestrator(&project, &connection_id, SystemClock.now())
    })
    .await;
    match saved {
        Ok(Some(connection)) => {
            refresh_index(&state);
            json_response(StatusCode::OK, &json!({"revoked": connection}))
        }
        Ok(None) => error_response(
            StatusCode::NOT_FOUND,
            "connection_not_found",
            "No active orchestrator connection has this ID.",
            "Refresh the list; it may have ended already.",
        ),
        Err(error) => runtime_error_response(&error),
    }
}
