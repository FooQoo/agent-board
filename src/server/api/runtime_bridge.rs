//! The routes of a card's run: `POST …/tasks/{id}/run` starts it, and `GET …/tasks/{id}/run`
//! reads it. The start itself is a run operation (`server::runs::start`).

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use super::parse_task_id;
use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::server::response::{
    refused, refused_as, runtime_error, runtime_error_response, server_failed,
};
use crate::server::runs::start::{Alone, Order, Refusal, StartError, start_by_person};
use crate::server::store::parse_project_id;
use crate::system::{store::RuntimeError, store::WorkId};

/// `POST /api/projects/{project}/tasks/{id}/run`: a person (on the board page or through an
/// orchestrator chat) starts the card's run.
pub(super) async fn run_board_task(
    State(state): State<Arc<AppState>>,
    AxumPath((raw_project, raw_id)): AxumPath<(String, String)>,
    body: axum::body::Bytes,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let task_id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    // `{"ignoreOrder": true}` is a person's choice to run the card before the cards that come
    // first in its epic.
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    let ignore = body
        .get("ignoreOrder")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let order = if ignore { Order::Ignore } else { Order::Keep };
    // `{"agentId": "A-2"}` is a person's choice of the agent that runs the card this time.
    let agent = body
        .get("agentId")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    // `{"force": true}` is the user's explicit instruction to run a planned epic's card alone,
    // outside the epic's run (`orchestrate run --force`). Without it such a card only continues
    // a forced run of its own; the board page starts the epic's run instead.
    let force = body
        .get("force")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let alone = if force { Alone::Forced } else { Alone::Checked };
    let started = tokio::task::spawn_blocking(move || {
        start_by_person(&state, &project_id, task_id, order, agent.as_deref(), alone)
    })
    .await;
    match started {
        Ok(Ok(work_id)) => (
            StatusCode::ACCEPTED,
            Json(serde_json::json!({ "workId": work_id.0, "queued": true })),
        )
            .into_response(),
        Ok(Err(StartError::Cli(error))) => runtime_error_response(&error),
        Ok(Err(StartError::Runtime(error))) => runtime_error(error),
        Ok(Err(StartError::Refused {
            kind: Refusal::Order(blocker),
            reason,
        })) => refused_as(
            "blocked_by_order",
            reason,
            serde_json::json!({ "blockedBy": blocker }),
        ),
        Ok(Err(StartError::Refused {
            kind: Refusal::EpicRun(epic),
            reason,
        })) => refused_as(
            "epic_run_required",
            reason,
            serde_json::json!({ "epicId": epic }),
        ),
        Ok(Err(StartError::Refused {
            kind: Refusal::NoAgentForRole,
            reason,
        })) => refused_as("no_agent_for_role", reason, serde_json::json!({})),
        Ok(Err(StartError::Refused { reason, .. })) => refused(reason),
        Err(error) => server_failed(error),
    }
}

/// The state of the latest run started from the board for a task: `none`, `queued`,
/// `running`, or `ended` with its exit code and any permission denials.
pub(super) async fn board_task_run_state(
    State(state): State<Arc<AppState>>,
    AxumPath((raw_project, raw_id)): AxumPath<(String, String)>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let task_id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    match board_run_json(&state, &project_id, task_id) {
        Ok(body) => Json(body).into_response(),
        Err(error) => runtime_error(error),
    }
}

/// The answer of `GET …/tasks/{id}/run`; the card detail carries the same object.
pub(crate) fn board_run_json(
    state: &AppState,
    project_id: &ProjectId,
    task_id: i64,
) -> Result<serde_json::Value, RuntimeError> {
    let files = FileStore::open(&state.shared);
    let mut body = board_run_body(state, project_id, task_id)?;
    // The card of the epic's order that keeps this card from running yet, if any.
    body["orderBlockedBy"] = crate::server::epic_order::order_blocker(&files, project_id, task_id)
        .ok()
        .flatten()
        .into();
    // The agent that runs the card now, for the resume bar: it offers the agent first, and
    // another to change to.
    let task = files.task(project_id, task_id).ok();
    body["agentId"] = task.as_ref().and_then(|task| task.agent_id.clone()).into();
    let epic = task.as_ref().and_then(|task| task.epic_id.as_deref());
    body["forced"] = continues_forced(state, project_id, task_id, epic).into();
    Ok(body)
}

/// [`board_run_json`] with the card's order and agent taken from a board read already made (see
/// [`FileStore::board_of`]), so the project's files are not read again.
pub(crate) fn board_run_json_in(
    state: &AppState,
    board: &crate::business::store::reader::ProjectSnapshot,
    task_id: i64,
) -> Result<serde_json::Value, RuntimeError> {
    let mut body = board_run_body(state, &board.project.id, task_id)?;
    body["orderBlockedBy"] = crate::server::epic_order::order_blocker_in(board, task_id).into();
    let task = board.tasks.iter().find(|task| task.id == task_id);
    body["agentId"] = task.and_then(|task| task.agent_id.clone()).into();
    let epic = task.and_then(|task| task.epic_id.as_deref());
    body["forced"] = continues_forced(state, &board.project.id, task_id, epic).into();
    Ok(body)
}

/// Whether the card belongs to a planned epic and its next run continues a run a person
/// explicitly had started alone: the board page then opens the card's own log, where the run is
/// resumed, instead of the epic's.
fn continues_forced(
    state: &AppState,
    project_id: &ProjectId,
    task_id: i64,
    epic: Option<&str>,
) -> bool {
    use crate::server::runs::start::alone::{Standing, standing};
    matches!(
        standing(state, project_id, task_id, epic),
        Ok(Standing::Continues)
    )
}

/// The parts of [`board_run_json`] that come from the run database, without the card's order
/// and agent.
fn board_run_body(
    state: &AppState,
    project_id: &ProjectId,
    task_id: i64,
) -> Result<serde_json::Value, RuntimeError> {
    let run = state
        .runtime
        .store
        .board_run_state(project_id.as_str(), task_id)?;
    // Whether a note could resume the card's session: the chat composer says "send and
    // resume" for a card that has one.
    let saved = matches!(
        state
            .runtime
            .store
            .board_saved_session(project_id.as_str(), task_id),
        Ok(Some(_))
    );
    let mut body = serde_json::to_value(&run).unwrap_or_default();
    body["savedSession"] = saved.into();
    if run.state == "queued"
        && let Some(work) = run.work_id
        && let Some(limit) = state.runtime.scheduler.queued_agent_limit(WorkId(work))?
    {
        body["agentLimit"] = serde_json::json!(limit);
    }
    // Why the card's run stopped (the run state's reason), for the resume bar.
    body["reason"] = state
        .run_states
        .project(project_id.as_str())
        .cards
        .get(&task_id)
        .and_then(|info| info.reason)
        .map(crate::domain::RunReason::as_str)
        .into();
    Ok(body)
}
