//! Agent routes: the registry and the assignment of a card to an agent. Only a person uses them
//! (the write guard has already checked the page token).

use std::num::NonZeroU32;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, patch, post, put};
use serde::Deserialize;
use serde_json::json;

use super::parse_task_id;
use crate::business::store::AgentRoles;
use crate::clock::{Clock, SystemClock};
use crate::server::AppState;
use crate::server::request::StrictJson;
use crate::server::response::{json_response, runtime_error_response};
use crate::server::store::{parse_project_id, refresh_index, with_request_files};

/// The agent routes every entrance serves.
pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/projects/{project_id}/agents",
            get(list_agents).post(register_agent),
        )
        .route(
            "/api/projects/{project_id}/agents/first",
            post(prepare_first_agent),
        )
        .route(
            "/api/projects/{project_id}/agents/{agent_id}",
            patch(update_agent).delete(archive_agent),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/agent",
            put(assign_task_agent),
        )
}

macro_rules! project_of {
    ($raw:expr) => {
        match parse_project_id(&$raw) {
            Ok(id) => id,
            Err(error) => return runtime_error_response(&error),
        }
    };
}

/// `GET .../agents`
pub(super) async fn list_agents(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
) -> Response {
    let project = project_of!(raw_project);
    match with_request_files(&state, &headers, move |files| files.list_agents(&project)).await {
        Ok(agents) => json_response(StatusCode::OK, &json!({"agents": agents})),
        Err(error) => runtime_error_response(&error),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RegisterAgentInput {
    name: String,
    /// Both roles off when left out: the agent has no role.
    #[serde(default)]
    roles: AgentRoles,
    #[serde(default)]
    tool: Option<String>,
}

/// `POST .../agents`: register an agent.
pub(super) async fn register_agent(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
    StrictJson(input): StrictJson<RegisterAgentInput>,
) -> Response {
    let project = project_of!(raw_project);
    let saved = with_request_files(&state, &headers, move |files| {
        files.register_agent(
            &project,
            &input.name,
            input.roles,
            input.tool.as_deref(),
            SystemClock.now(),
        )
    })
    .await;
    match saved {
        Ok(agent) => {
            refresh_index(&state);
            json_response(StatusCode::CREATED, &json!({"agent": agent}))
        }
        Err(error) => runtime_error_response(&error),
    }
}

/// `POST .../agents/first`: prepare the first agent, with both roles, for a board with none.
pub(super) async fn prepare_first_agent(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
) -> Response {
    let project = project_of!(raw_project);
    let saved = with_request_files(&state, &headers, move |files| {
        files.prepare_first_agent(&project, SystemClock.now())
    })
    .await;
    match saved {
        Ok(agent_id) => {
            refresh_index(&state);
            json_response(StatusCode::OK, &json!({"agentId": agent_id}))
        }
        Err(error) => runtime_error_response(&error),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct UpdateAgentInput {
    #[serde(default, deserialize_with = "present_session_limit")]
    max_sessions: Option<NonZeroU32>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    roles: Option<AgentRoles>,
    #[serde(default)]
    tool: Option<String>,
}

fn present_session_limit<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<NonZeroU32>, D::Error> {
    NonZeroU32::deserialize(deserializer).map(Some)
}

/// `PATCH .../agents/{agent_id}`: change an agent’s settings.
pub(super) async fn update_agent(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, agent_id)): Path<(String, String)>,
    StrictJson(input): StrictJson<UpdateAgentInput>,
) -> Response {
    let project = project_of!(raw_project);
    let saved = with_request_files(&state, &headers, move |files| {
        files.update_agent(
            &project,
            &agent_id,
            input.name.as_deref(),
            input.roles,
            input.tool.as_deref(),
            input.max_sessions,
        )
    })
    .await;
    match saved {
        Ok(agent) => {
            refresh_index(&state);
            json_response(StatusCode::OK, &json!({"agent": agent}))
        }
        Err(error) => runtime_error_response(&error),
    }
}

/// `DELETE .../agents/{agent_id}`: delete (archive) an agent that has no Doing card, no card the
/// board runs and shows Running, and no active connection.
pub(super) async fn archive_agent(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, agent_id)): Path<(String, String)>,
) -> Response {
    let project = project_of!(raw_project);
    let saved = with_request_files(&state, &headers, move |files| {
        files.archive_agent(
            &project,
            &agent_id,
            &crate::system::runs::state::overlay_tasks,
            SystemClock.now(),
        )
    })
    .await;
    match saved {
        Ok(agent) => {
            refresh_index(&state);
            json_response(StatusCode::OK, &json!({"agent": agent}))
        }
        Err(error) => runtime_error_response(&error),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct AssignInput {
    /// The agent to give the task to; `null` takes the agent away (not for a Doing task).
    agent_id: Option<String>,
}

/// `PUT .../tasks/{id}/agent`: give a task to an agent. The generation goes up and a task a
/// session reported running goes back to waiting; a card the board runs and shows Running is
/// refused with `card_running`.
pub(super) async fn assign_task_agent(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_id)): Path<(String, String)>,
    StrictJson(input): StrictJson<AssignInput>,
) -> Response {
    let project = project_of!(raw_project);
    let id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    // The card's run follows the card's agent (see `agent_change`): a run that waits to start is
    // given up first, and queued again once the change is made or refused.
    let held = super::agent_change::hold_waiting_runs(&state, &project, id);
    let assigned = project.clone();
    let saved = with_request_files(&state, &headers, move |files| {
        files.assign_task_agent(
            &assigned,
            id,
            input.agent_id.as_deref(),
            &crate::system::runs::state::overlay_tasks,
            SystemClock.now(),
        )
    })
    .await;
    super::agent_change::follow_agent_change(&state, &headers, &project, id, held).await;
    match saved {
        Ok(task) => {
            refresh_index(&state);
            json_response(StatusCode::OK, &json!({"task": task}))
        }
        Err(error) => runtime_error_response(&error),
    }
}
