use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};

use super::runtime_actions::{
    answer_question, approve_plan, authorize_direct, create_change_request, enter_sleep,
    list_results, revise_result, run_work_now, wake_sleep,
};
use super::runtime_bridge::{board_task_run_state, run_board_task};
use crate::runtime::{
    ChangeRequest, CompletionCheck, NewWork, RuntimeError, RuntimeResult, WorkId, WorkItem,
    WorkKind,
};
use crate::server::AppState;

pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .merge(crate::server::epic_run::routes())
        .merge(super::worktree_settings::routes())
        .merge(super::worktrees::routes())
        .route("/api/runtime/events", get(runtime_events))
        .route(
            "/api/runtime/projects/{project_id}/summary",
            get(runtime_summary),
        )
        .route("/api/runtime/projects/{project_id}/work", post(create_work))
        .route(
            "/api/runtime/work/{work_id}/approve-plan",
            post(approve_plan),
        )
        .route(
            "/api/runtime/work/{work_id}/authorize-direct",
            post(authorize_direct),
        )
        .route(
            "/api/runtime/work/{work_id}/change-requests",
            post(create_change_request),
        )
        .route("/api/runtime/work/{work_id}/run", post(run_work_now))
        .route(
            "/api/projects/{project_id}/tasks/{id}/run",
            post(run_board_task).get(board_task_run_state),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/run/stop",
            post(super::run_stop::stop_board_run),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/run/log",
            get(super::run_log::run_log),
        )
        .route("/api/runtime/work/{work_id}/results", get(list_results))
        .route(
            "/api/runtime/questions/{question_id}/answer",
            post(answer_question),
        )
        .route(
            "/api/runtime/results/{result_id}/revise",
            post(revise_result),
        )
        .route("/api/runtime/sleep/enter", post(enter_sleep))
        .route("/api/runtime/sleep/wake", post(wake_sleep))
}

#[derive(Serialize)]
struct RuntimeSummary {
    sleeping: bool,
    items: Vec<RuntimeSummaryItem>,
}

#[derive(Serialize)]
struct RuntimeSummaryItem {
    work: WorkItem,
    waiting_reason: Option<String>,
    retry_at: Option<i64>,
    pending_change_requests: Vec<ChangeRequest>,
    results: Vec<RuntimeResult>,
    completion: CompletionCheck,
}

#[derive(Deserialize)]
struct CreateWorkBody {
    workspace: PathBuf,
    kind: WorkKind,
    parent_epic_id: Option<WorkId>,
    title: String,
    rank: Option<i64>,
}

pub(super) fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

pub(super) fn runtime_error(error: RuntimeError) -> Response {
    let status = match error {
        RuntimeError::NotFound(_) => StatusCode::NOT_FOUND,
        RuntimeError::InvalidInput(_) => StatusCode::BAD_REQUEST,
        RuntimeError::Conflict(_)
        | RuntimeError::CompletionBlocked(_)
        | RuntimeError::DocumentIntegrity(_) => StatusCode::CONFLICT,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (
        status,
        Json(serde_json::json!({ "error": error.to_string() })),
    )
        .into_response()
}

async fn runtime_events(
    State(state): State<Arc<AppState>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = BroadcastStream::new(state.runtime.subscribe()).filter_map(|item| match item {
        Ok(event) => Some(Ok(Event::default()
            .event(event.kind)
            .data(serde_json::to_string(&event).unwrap_or_default()))),
        Err(_) => Some(Ok(Event::default().event("resync").data("{}"))),
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

async fn runtime_summary(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Response {
    let sleeping = match state.runtime.store.is_sleeping() {
        Ok(v) => v,
        Err(e) => return runtime_error(e),
    };
    let works = match state.runtime.store.project_work(&project_id) {
        Ok(v) => v,
        Err(e) => return runtime_error(e),
    };
    let mut items = Vec::with_capacity(works.len());
    for work in works {
        let wait = match state.runtime.scheduler.waiting_reason(work.id) {
            Ok(v) => v,
            Err(e) => return runtime_error(e),
        };
        let (waiting_reason, retry_at) = match wait {
            Some((r, t)) => (Some(r), t),
            None => (None, None),
        };
        let pending_change_requests = match state.runtime.store.pending_change_requests(work.id) {
            Ok(v) => v,
            Err(e) => return runtime_error(e),
        };
        let results = match state.runtime.store.list_results(work.id) {
            Ok(v) => v,
            Err(e) => return runtime_error(e),
        };
        let completion = match state.runtime.store.evaluate_completion(work.id) {
            Ok(v) => v,
            Err(e) => return runtime_error(e),
        };
        items.push(RuntimeSummaryItem {
            work,
            waiting_reason,
            retry_at,
            pending_change_requests,
            results,
            completion,
        });
    }
    Json(RuntimeSummary { sleeping, items }).into_response()
}

async fn create_work(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(body): Json<CreateWorkBody>,
) -> Response {
    match state.runtime.store.create_work(NewWork {
        project_id: &project_id,
        workspace: &body.workspace,
        kind: body.kind,
        parent_epic_id: body.parent_epic_id,
        title: &body.title,
        rank: body.rank.unwrap_or(0),
    }) {
        Ok(item) => {
            state
                .runtime
                .notify("work_created", Some(item.id), Some(item.version));
            (StatusCode::CREATED, Json(item)).into_response()
        }
        Err(e) => runtime_error(e),
    }
}
