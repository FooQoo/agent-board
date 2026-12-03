//! Orchestrator routes: a person approves or denies a chat's request on the phone or the PC,
//! lists the approved chats, and ends one. They sit behind the same guards as every other
//! write, and read no connection secret: an orchestrator cannot approve itself.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use serde_json::json;

use crate::clock::{Clock, SystemClock};
use crate::error::CliError;
use crate::file_store::ApprovedVia;
use crate::server::AppState;
use crate::server::response::{json_response, runtime_error_response};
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
                        "tool": a.tool,
                        "workingFolder": a.working_folder,
                        "sessionLabel": a.session_label,
                        "phrase": a.phrase,
                        "createdAt": crate::clock::format_utc(q.created_at),
                        "expiresAt": crate::clock::format_utc(
                            q.created_at + chrono::Duration::seconds(crate::file_store::qa::APPROVAL_LIFETIME_SECONDS)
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
        files.approve_orchestrator(&project, &question_id, via, SystemClock.now())
    })
    .await;
    match saved {
        Ok(connection) => {
            refresh_index(&state);
            json_response(StatusCode::OK, &json!({"orchestrator": connection}))
        }
        Err(error) => runtime_error_response(&error),
    }
}

/// The body a deny may carry: `{"text": "..."}` answers with the choice `other` and its note.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct DenyBody {
    text: String,
}

/// The note of a deny, if its body has one. An empty body is a plain deny.
fn deny_note(body: &[u8]) -> Result<Option<String>, CliError> {
    if body.iter().all(u8::is_ascii_whitespace) {
        return Ok(None);
    }
    serde_json::from_slice::<DenyBody>(body)
        .map(|b| Some(b.text))
        .map_err(|_| CliError::InvalidValue {
            field: "body".into(),
            reason: "A deny has no body, or {\"text\": \"...\"} for the choice other.".into(),
        })
}

/// `POST .../orchestrators/requests/{question_id}/deny`
async fn deny_request(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, question_id)): Path<(String, String)>,
    body: Bytes,
) -> Response {
    let project = project_of!(raw_project);
    let note = match deny_note(&body) {
        Ok(note) => note,
        Err(error) => return runtime_error_response(&error),
    };
    let saved = with_request_files(&state, &headers, move |files| {
        files.deny_orchestrator(&project, &question_id, note.as_deref(), SystemClock.now())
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
        Ok(None) => json_response(
            StatusCode::NOT_FOUND,
            &json!({"error": {
                "code": "connection_not_found",
                "message": "No active orchestrator connection has this ID.",
                "reason": "Refresh the list; it may have ended already.",
            }}),
        ),
        Err(error) => runtime_error_response(&error),
    }
}
