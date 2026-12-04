//! The planning run of a request as the run of its owner: the same state, stop, and resume as a
//! card's run, found from the request. `GET …/messages/{id}/run` reads the run and the reason it
//! stopped, `POST` continues it (with another agent, and with a note), and `POST …/run/stop` stops
//! it. The log is `GET …/messages/{id}/run/log` (see `run_log`).

use std::sync::Arc;

use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};

use self::resume::{Continued, ResumeError, continue_plan, stop_active};
use super::runtime::runtime_error;
use crate::domain::ProjectId;
use crate::runtime::{RunOwner, WorkId};
use crate::server::AppState;
use crate::server::response::runtime_error_response;
use crate::server::store::parse_project_id;

/// The routes of a request's planning run.
pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/projects/{project_id}/messages/{message_id}/run",
            get(request_run).post(resume_request_run),
        )
        .route(
            "/api/projects/{project_id}/messages/{message_id}/run/stop",
            post(stop_request_run),
        )
        .route(
            "/api/projects/{project_id}/messages/{message_id}/run/log",
            get(super::run_log::request_run_log),
        )
}

mod brief;
pub(crate) mod resume;

fn conflict(reason: &str) -> Response {
    (
        StatusCode::CONFLICT,
        Json(serde_json::json!({ "error": reason })),
    )
        .into_response()
}

/// Why the planning run of the request stopped, as the run state's reason code. A plan that ended
/// well has none to give, and neither has a request that never planned.
pub(crate) fn plan_reason(
    state: &AppState,
    project: &ProjectId,
    request_id: &str,
) -> Option<&'static str> {
    let owner = RunOwner::Request(request_id.to_owned());
    let run = state
        .runtime
        .store
        .board_run_state_of(project.as_str(), &owner)
        .ok()?;
    let finished_well = run.state == "ended"
        && run.exit_code == Some(0)
        && !run.stopped
        && run.denied_tools.is_empty();
    if finished_well {
        return None;
    }
    let now = chrono::Utc::now().timestamp();
    crate::runtime::run_state::request_run_state(
        &state.runtime.store,
        project.as_str(),
        request_id,
        now,
    )
    .ok()
    .flatten()?
    .reason
    .map(crate::domain::RunReason::as_str)
}

/// `GET …/messages/{id}/run`: the planning run of the request.
pub(super) async fn request_run(
    headers: axum::http::HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, id)): Path<(String, String)>,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(project) => project,
        Err(error) => return runtime_error_response(&error),
    };
    let owner = RunOwner::Request(id.clone());
    let run = match state
        .runtime
        .store
        .board_run_state_of(project.as_str(), &owner)
    {
        Ok(run) => run,
        Err(error) => return runtime_error(error),
    };
    let mut body = serde_json::to_value(&run).unwrap_or_default();
    body["savedSession"] = matches!(
        state
            .runtime
            .store
            .board_saved_session_of(project.as_str(), &owner),
        Ok(Some(_))
    )
    .into();
    body["agentId"] = state
        .runtime
        .store
        .latest_run_agent_of(project.as_str(), &owner)
        .ok()
        .flatten()
        .into();
    body["reason"] = plan_reason(&state, &project, &id).into();
    // Why the answers to the plan's questions could not continue it; absent otherwise.
    if let Some(blocked) = super::plan_answers::blocked_reason(&project, &id) {
        let lang = super::finish::refusal_lang::response_lang(&state, &headers);
        body["answersBlocked"] = crate::server::refusal_text::localize(&blocked, lang).into();
    }
    if run.state == "queued"
        && let Some(work) = run.work_id
        && let Ok(Some(limit)) = state.runtime.scheduler.queued_agent_limit(WorkId(work))
    {
        body["agentLimit"] = serde_json::json!(limit);
    }
    Json(body).into_response()
}

/// `POST …/messages/{id}/run` with `{agentId?, note?}`: continues the planning run.
pub(super) async fn resume_request_run(
    State(state): State<Arc<AppState>>,
    Path((raw_project, id)): Path<(String, String)>,
    body: axum::body::Bytes,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(project) => project,
        Err(error) => return runtime_error_response(&error),
    };
    let wanted: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    let text = |key: &str| {
        wanted
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    let (agent, note) = (text("agentId"), text("note"));
    let result = tokio::task::spawn_blocking(move || {
        continue_plan(
            &state,
            &project,
            &id,
            agent.as_deref(),
            note.as_deref().map(resume::Note::Person),
        )
    })
    .await;
    match result {
        Ok(Ok(Continued::Live)) => {
            (StatusCode::OK, Json(serde_json::json!({ "live": true }))).into_response()
        }
        Ok(Ok(Continued::Run(work))) => (
            StatusCode::ACCEPTED,
            Json(serde_json::json!({ "workId": work, "queued": true })),
        )
            .into_response(),
        Ok(Err(ResumeError::Refused(reason))) => conflict(&reason),
        Ok(Err(ResumeError::Cli(error))) => runtime_error_response(&error),
        Ok(Err(ResumeError::Runtime(error))) => runtime_error(error),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

/// Stops the active run of an owner: a run that waits to start is canceled, a live one is
/// interrupted and its end is read as a stop, and one that is not going changes nothing. Whether
/// a run was stopped; the error is the reason it could not be.
pub(crate) fn stop_owner_run(
    state: &AppState,
    project: &ProjectId,
    owner: &RunOwner,
) -> Result<bool, String> {
    let run = state
        .runtime
        .store
        .board_run_state_of(project.as_str(), owner)
        .map_err(|e| e.to_string())?;
    match (run.state, run.work_id) {
        ("queued", Some(work)) => {
            state
                .runtime
                .store
                .cancel_failed_board_run(work)
                .map_err(|e| e.to_string())?;
            let _ = state
                .runtime
                .store
                .request_board_run_stop(WorkId(work), chrono::Utc::now().timestamp());
            Ok(true)
        }
        ("running", _) => {
            if stop_active(state, project, owner) {
                Ok(true)
            } else {
                Err("The run did not leave after it was interrupted; stop it again.".to_owned())
            }
        }
        _ => Ok(false),
    }
}

/// `POST …/messages/{id}/run/stop`: stops the planning run. A run that waits to start is
/// canceled; one that is not going changes nothing.
pub(super) async fn stop_request_run(
    State(state): State<Arc<AppState>>,
    Path((raw_project, id)): Path<(String, String)>,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(project) => project,
        Err(error) => return runtime_error_response(&error),
    };
    let owner = RunOwner::Request(id);
    let outcome =
        tokio::task::spawn_blocking(move || stop_owner_run(&state, &project, &owner)).await;
    match outcome {
        Ok(Ok(stopped)) => Json(serde_json::json!({ "stopped": stopped })).into_response(),
        Ok(Err(reason)) => conflict(&reason),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}
