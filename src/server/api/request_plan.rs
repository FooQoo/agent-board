//! Planning a request that names no card: the board starts a session of the project's default
//! agent, which asks its questions with `message ask` and registers the epic and tasks in the
//! Backlog itself. The run is linked to the request, and the request's detail shows what the
//! run created.

use std::sync::Arc;
use std::sync::Mutex;

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use super::rap::{now_secs, rap_error};
use super::rap_bridge::{manual_run_blocker, provider_for_tool};
use super::run_brief::plan_brief;
use crate::domain::{Actor, ProjectId};
use crate::file_store::FileStore;
use crate::file_store::bindings::resolve_project;
use crate::file_store::qa::{MessageView, RequestStatus, RequestView};
use crate::rap::scheduler::Provider;
use crate::rap::{NewWork, RequestPlanRun, WorkKind};
use crate::server::AppState;
use crate::server::response::agpj_error_response;
use crate::server::store::{parse_project_id, refresh_index, with_files};

fn conflict(reason: &str) -> Response {
    (
        StatusCode::CONFLICT,
        Json(serde_json::json!({ "error": reason })),
    )
        .into_response()
}

/// Serializes the checks and the start of planning runs, like "Run now" does for cards.
static PLAN_START_LOCK: Mutex<()> = Mutex::new(());

/// The provider that plans for a project: the one of its default agent's tool. The error is
/// the response that refuses the start, with the reason.
pub(crate) async fn plan_provider(
    state: &AppState,
    project: &ProjectId,
) -> Result<Provider, Response> {
    let project = project.clone();
    match with_files(state, move |store| store.default_agent_tool(&project)).await {
        Ok(Some((_, tool))) => provider_for_tool(Some(&tool)).ok_or_else(no_tool),
        Ok(None) => Err(no_tool()),
        Err(error) => Err(agpj_error_response(&error)),
    }
}

fn no_tool() -> Response {
    conflict(
        "The project's default agent has no tool set; choose a tool for it in settings, then send the request again.",
    )
}

/// `POST …/messages/{id}/plan`: start the planning session of a request that has no target
/// card, and accept the request for it.
pub(super) async fn plan_request(
    State(state): State<Arc<AppState>>,
    AxumPath((raw_project, id)): AxumPath<(String, String)>,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(project) => project,
        Err(error) => return agpj_error_response(&error),
    };
    start_request_plan(&state, &project, &id).await
}

/// Starts the planning run of the open request `id`. Refused with 409 when the request has a
/// target card or is not open, when it already started a plan, when the default agent has no
/// tool, or when no session can start now.
pub(crate) async fn start_request_plan(
    state: &AppState,
    project: &ProjectId,
    id: &str,
) -> Response {
    let (pid, rid) = (project.clone(), id.to_owned());
    let request = match with_files(state, move |store| store.message(&pid, &rid)).await {
        Ok(MessageView::Request(request)) => request,
        Ok(MessageView::Question(_)) => return conflict("Only a request can be planned."),
        Err(error) => return agpj_error_response(&error),
    };
    if request.target_task_id.is_some() {
        return conflict("A request for a card is a note for it and starts no plan.");
    }
    if request.status != RequestStatus::Open {
        return conflict("Only an open request can be planned.");
    }
    let provider = match plan_provider(state, project).await {
        Ok(provider) => provider,
        Err(response) => return response,
    };
    let files = FileStore::open(&state.shared);
    let workspace = match resolve_project(&files, project) {
        Ok((_, workspace)) => workspace,
        Err(error) => return agpj_error_response(&error),
    };
    let _guard = PLAN_START_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    match state.rap.store.request_plan_run(project.as_str(), id) {
        Ok(Some(_)) => return conflict("This request already started a plan."),
        Ok(None) => {}
        Err(error) => return rap_error(error),
    }
    if let Some(reason) = manual_run_blocker(state, &workspace, provider, now_secs()) {
        return conflict(&reason);
    }
    match begin(state, &files, project, &request, &workspace, provider) {
        Ok(work_id) => {
            refresh_index(state);
            (
                StatusCode::ACCEPTED,
                Json(serde_json::json!({
                    "workId": work_id,
                    "requestId": id,
                    "queued": true,
                })),
            )
                .into_response()
        }
        Err(response) => *response,
    }
}

/// Creates the planning work item, links it to the request, accepts the request, and queues
/// the run. The request is accepted before the run is queued, so a session never starts for a
/// request that is still open.
fn begin(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    request: &RequestView,
    workspace: &std::path::Path,
    provider: Provider,
) -> Result<i64, Box<Response>> {
    let title = format!("Plan request {}", request.id);
    let item = state
        .rap
        .store
        .create_work(NewWork {
            project_id: project.as_str(),
            workspace,
            kind: WorkKind::Task,
            parent_epic_id: None,
            title: &title,
            rank: 0,
        })
        .map_err(|e| Box::new(rap_error(e)))?;
    // Planning is authorized so the scheduler may claim the work item as a planning session;
    // the session registers the plan itself, so it never reaches the plan-approval flow.
    state
        .rap
        .scheduler
        .configure_work(item.id, provider, true)
        .map_err(|e| Box::new(rap_error(e)))?;
    let brief = plan_brief(project.as_str(), &request.id, &request.body);
    state
        .rap
        .store
        .link_request_run(item.id, project.as_str(), &request.id, &brief)
        .map_err(|e| Box::new(rap_error(e)))?;
    files
        .accept_message(project, &request.id, Actor::Ai, crate::clock::now())
        .map_err(|error| Box::new(agpj_error_response(&error)))?;
    state.rap.enqueue_manual_run(item.id);
    state
        .rap
        .notify("planning_started", Some(item.id), Some(item.version));
    Ok(item.id.0)
}

/// What a planning run created: the epics and tasks that appeared on the board while it ran.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct CreatedByPlan {
    epics: Vec<CreatedEpic>,
    tasks: Vec<CreatedTask>,
}

#[derive(Debug, serde::Serialize)]
struct CreatedEpic {
    id: String,
    name: String,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct CreatedTask {
    id: i64,
    title: String,
    task_status: String,
}

/// The epics and tasks created during the run, from the board's files. A run that is still
/// going counts what exists so far.
fn created_during(
    files: &FileStore,
    project: &ProjectId,
    run: &RequestPlanRun,
) -> Result<CreatedByPlan, crate::error::AgpjError> {
    let from = run.started_at;
    let to = run.ended_at.map_or(i64::MAX, |end| end.saturating_add(5));
    let within = |at: chrono::DateTime<chrono::Utc>| (from..=to).contains(&at.timestamp());
    let board = files.board(project)?;
    Ok(CreatedByPlan {
        epics: board
            .epics
            .iter()
            .filter(|epic| within(epic.created_at))
            .map(|epic| CreatedEpic {
                id: epic.id.to_string(),
                name: epic.name.clone(),
            })
            .collect(),
        tasks: board
            .tasks
            .iter()
            .filter(|task| within(task.created_at))
            .map(|task| CreatedTask {
                id: task.id,
                title: task.title.clone(),
                task_status: format!("{:?}", task.task_status).to_lowercase(),
            })
            .collect(),
    })
}

/// `GET …/messages/{id}`: the message as `message_response` returns it, and for a request that
/// started a plan, the run and what it created under `plan`.
pub(super) async fn message_detail(
    State(state): State<Arc<AppState>>,
    AxumPath((raw_project, id)): AxumPath<(String, String)>,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(project) => project,
        Err(error) => return agpj_error_response(&error),
    };
    let run = match state.rap.store.request_plan_run(project.as_str(), &id) {
        Ok(run) => run,
        Err(error) => return rap_error(error),
    };
    let Some(run) = run else {
        return crate::server::messages::message_response(state.shared.clone(), raw_project, id)
            .await;
    };
    let (pid, rid) = (project.clone(), id.clone());
    let result = with_files(&state, move |store| {
        let message = store.message(&pid, &rid)?;
        let created = created_during(&store, &pid, &run)?;
        Ok((message, created, run))
    })
    .await;
    match result {
        Ok((MessageView::Request(request), created, run)) => {
            crate::server::response::json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "request": request,
                    "plan": {
                        "workId": run.work_id,
                        "state": if run.ended_at.is_some() { "ended" } else { "running" },
                        "startedAt": run.started_at,
                        "endedAt": run.ended_at,
                        "exitCode": run.exit_code,
                        "created": created,
                    },
                }),
            )
        }
        Ok((MessageView::Question(_), _, _)) => {
            crate::server::messages::message_response(state.shared.clone(), raw_project, id).await
        }
        Err(error) => agpj_error_response(&error),
    }
}
