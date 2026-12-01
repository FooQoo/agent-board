//! Planning a request that names no card: the board starts a session of the first agent with the
//! planning role, which asks its questions with `message ask` and registers the epic and tasks in the
//! Backlog itself. The run is linked to the request, and the request's detail shows what the
//! run created.

use std::sync::Arc;
use std::sync::Mutex;

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use super::rap::{now_secs, rap_error};
use super::rap_bridge::{RunBlock, provider_for_tool, run_blocker};
use super::request_plan_detail::Baseline;
use super::run_brief::plan_brief;
use crate::domain::{Actor, ProjectId};
use crate::file_store::bindings::resolve_project;
use crate::file_store::qa::{MessageView, RequestStatus, RequestView};
use crate::file_store::{FileStore, PlanningAgent};
use crate::rap::scheduler::Provider;
use crate::rap::{NewWork, WorkKind};
use crate::server::AppState;
use crate::server::response::rap_error_response;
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

/// The agent that plans a request and the provider of its tool. The error is
/// the response that refuses the start, with the reason.
pub(crate) async fn plan_agent(
    state: &AppState,
    project: &ProjectId,
) -> Result<(String, Provider), Response> {
    let project = project.clone();
    let shared = state.shared.clone();
    match with_files(state, move |store| store.planning_agent(&project)).await {
        Ok(PlanningAgent::Ready { agent_id, tool }) => {
            let provider = provider_for_tool(&shared, Some(&tool)).ok_or_else(no_tool)?;
            Ok((agent_id, provider))
        }
        Ok(PlanningAgent::NoTool { .. }) => Err(no_tool()),
        Err(crate::error::CliError::NoAgentForRole { .. }) => Err(conflict(
            "No agent has the planning role; give an agent the planning role in settings, then send the request again.",
        )),
        Err(error) => Err(rap_error_response(&error)),
    }
}

fn no_tool() -> Response {
    conflict(
        "The agent that plans the request has no tool set; choose a tool for it in settings, then send the request again.",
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
        Err(error) => return rap_error_response(&error),
    };
    start_request_plan(&state, &project, &id, false).await
}

/// Starts the planning run of the open request `id`. Refused with 409 when the request has a
/// target card or is not open, when it already started a plan, when no agent has the planning role
/// or its tool cannot run. A busy agent leaves the request queued.
pub(crate) async fn start_request_plan(
    state: &AppState,
    project: &ProjectId,
    id: &str,
    implement: bool,
) -> Response {
    let (pid, rid) = (project.clone(), id.to_owned());
    let request = match with_files(state, move |store| store.message(&pid, &rid)).await {
        Ok(MessageView::Request(request)) => request,
        Ok(MessageView::Question(_)) => return conflict("Only a request can be planned."),
        Err(error) => return rap_error_response(&error),
    };
    if request.target_task_id.is_some() {
        return conflict("A request for a card is a note for it and starts no plan.");
    }
    if request.status != RequestStatus::Open {
        return conflict("Only an open request can be planned.");
    }
    let agent = match plan_agent(state, project).await {
        Ok(provider) => provider,
        Err(response) => return response,
    };
    let files = FileStore::open(&state.shared);
    let (name, workspace) = match resolve_project(&files, project) {
        Ok(pair) => pair,
        Err(error) => return rap_error_response(&error),
    };
    let _guard = PLAN_START_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    match state.rap.store.request_plan_run(project.as_str(), id) {
        Ok(Some(_)) => return conflict("This request already started a plan."),
        Ok(None) => {}
        Err(error) => return rap_error(error),
    }
    if let Some(RunBlock::Refused(reason)) =
        run_blocker(state, &workspace, agent.1, (project, &agent.0), now_secs())
    {
        return conflict(&reason);
    }
    match begin(
        state,
        project,
        &name,
        &request,
        &workspace,
        (&agent.0, agent.1),
        implement,
    ) {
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
    project: &ProjectId,
    name: &str,
    request: &RequestView,
    workspace: &std::path::Path,
    agent: (&str, Provider),
    implement: bool,
) -> Result<i64, Box<Response>> {
    let files = &FileStore::open(&state.shared);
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
    let brief = plan_brief(name, &request.id, &request.body, implement);
    let baseline = Baseline::of(files, project).map_err(|e| Box::new(rap_error_response(&e)))?;
    state
        .rap
        .store
        .link_request_run(
            item.id,
            project.as_str(),
            &request.id,
            &brief,
            &baseline.encode(),
        )
        .map_err(|e| Box::new(rap_error(e)))?;
    if implement {
        state
            .rap
            .store
            .mark_request_implement(item.id)
            .map_err(|e| Box::new(rap_error(e)))?;
    }
    files
        .accept_request_for_plan(project, &request.id, Actor::Ai, crate::clock::now())
        .map_err(|error| Box::new(rap_error_response(&error)))?;
    // Only make the work claimable after its request is accepted.
    state
        .rap
        .scheduler
        .configure_agent_work(item.id, agent.1, true, Some(agent.0))
        .map_err(|e| Box::new(rap_error(e)))?;
    state.rap.enqueue_manual_run(item.id);
    state
        .rap
        .notify("planning_started", Some(item.id), Some(item.version));
    Ok(item.id.0)
}
