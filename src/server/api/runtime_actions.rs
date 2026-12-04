use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use super::runtime::now_secs;
use crate::runtime::{Evidence, QuestionId, ResultId, RevisionId, RuntimeResult, WorkId};
use crate::server::AppState;
use crate::server::response::runtime_error;

#[derive(Serialize)]
struct WorkResultsResponse {
    results: Vec<RuntimeResult>,
    evidence: Vec<Evidence>,
}

#[derive(Deserialize)]
pub(super) struct ApprovePlanBody {
    revision_id: RevisionId,
    authorized_by: String,
}

#[derive(Deserialize)]
pub(super) struct AuthorizeDirectBody {
    brief: String,
    authorized_by: String,
}

#[derive(Deserialize)]
pub(super) struct ChangeRequestBody {
    body: String,
}

#[derive(Deserialize)]
pub(super) struct AnswerQuestionBody {
    answer: String,
    answered_by: String,
}

pub(super) async fn approve_plan(
    State(state): State<Arc<AppState>>,
    Path(work_id): Path<i64>,
    Json(body): Json<ApprovePlanBody>,
) -> Response {
    let work = WorkId(work_id);
    match state.runtime.store.approve_plan_revision(
        work,
        body.revision_id,
        &body.authorized_by,
        now_secs(),
    ) {
        Ok(contract) => {
            let version = state.runtime.store.work(work).ok().map(|w| w.version);
            state.runtime.notify("plan_approved", Some(work), version);
            Json(contract).into_response()
        }
        Err(e) => runtime_error(e),
    }
}

pub(super) async fn authorize_direct(
    State(state): State<Arc<AppState>>,
    Path(work_id): Path<i64>,
    Json(body): Json<AuthorizeDirectBody>,
) -> Response {
    let work = WorkId(work_id);
    match state.runtime.store.authorize_direct_execution(
        work,
        body.brief.as_bytes(),
        &body.authorized_by,
        now_secs(),
    ) {
        Ok(contract) => {
            let version = state.runtime.store.work(work).ok().map(|w| w.version);
            state
                .runtime
                .notify("direct_authorized", Some(work), version);
            Json(contract).into_response()
        }
        Err(e) => runtime_error(e),
    }
}

pub(super) async fn create_change_request(
    State(state): State<Arc<AppState>>,
    Path(work_id): Path<i64>,
    Json(body): Json<ChangeRequestBody>,
) -> Response {
    let work = WorkId(work_id);
    match state
        .runtime
        .store
        .receive_change_request(work, &body.body, now_secs())
    {
        Ok(req) => {
            let version = state.runtime.store.work(work).ok().map(|w| w.version);
            state
                .runtime
                .notify("change_request_received", Some(work), version);
            (StatusCode::CREATED, Json(req)).into_response()
        }
        Err(e) => runtime_error(e),
    }
}

pub(super) async fn list_results(
    State(state): State<Arc<AppState>>,
    Path(work_id): Path<i64>,
) -> Response {
    let work = WorkId(work_id);
    let results = match state.runtime.store.list_results(work) {
        Ok(v) => v,
        Err(e) => return runtime_error(e),
    };
    let evidence = match state.runtime.store.list_evidence(work) {
        Ok(v) => v,
        Err(e) => return runtime_error(e),
    };
    Json(WorkResultsResponse { results, evidence }).into_response()
}

pub(super) async fn answer_question(
    State(state): State<Arc<AppState>>,
    Path(question_id): Path<i64>,
    Json(body): Json<AnswerQuestionBody>,
) -> Response {
    let qid = QuestionId(question_id);
    let now = now_secs();
    let answered =
        match state
            .runtime
            .store
            .answer_question(qid, &body.answer, &body.answered_by, now)
        {
            Ok(q) => q,
            Err(e) => return runtime_error(e),
        };
    match state
        .runtime
        .store
        .deliver_answer(qid, answered.session_id, now)
    {
        Ok(outcome) => {
            state
                .runtime
                .notify("question_answered", Some(answered.work_id), None);
            Json(serde_json::json!({ "question": answered, "delivery": outcome })).into_response()
        }
        Err(e) => runtime_error(e),
    }
}

pub(super) async fn revise_result(
    State(state): State<Arc<AppState>>,
    Path(result_id): Path<i64>,
    Json(body): Json<ChangeRequestBody>,
) -> Response {
    match state.runtime.store.request_revision_from_result(
        ResultId(result_id),
        &body.body,
        now_secs(),
    ) {
        Ok(req) => {
            state
                .runtime
                .notify("change_request_received", Some(req.work_id), None);
            (StatusCode::CREATED, Json(req)).into_response()
        }
        Err(e) => runtime_error(e),
    }
}

pub(super) async fn enter_sleep(State(state): State<Arc<AppState>>) -> Response {
    match state.runtime.store.enter_sleep(now_secs()) {
        Ok(()) => {
            state.runtime.notify("sleep_entered", None, None);
            Json(serde_json::json!({ "sleeping": true })).into_response()
        }
        Err(e) => runtime_error(e),
    }
}

pub(super) async fn wake_sleep(State(state): State<Arc<AppState>>) -> Response {
    match state.runtime.store.wake_from_sleep(now_secs()) {
        Ok(report) => {
            state.runtime.notify("sleep_woken", None, None);
            Json(report).into_response()
        }
        Err(e) => runtime_error(e),
    }
}

pub(super) async fn run_work_now(
    State(state): State<Arc<AppState>>,
    Path(work_id): Path<i64>,
) -> Response {
    let work = WorkId(work_id);
    if let Err(e) = state.runtime.store.work(work) {
        return runtime_error(e);
    }
    state.runtime.enqueue_manual_run(work);
    (
        StatusCode::ACCEPTED,
        Json(serde_json::json!({ "work_id": work.0, "queued": true })),
    )
        .into_response()
}
