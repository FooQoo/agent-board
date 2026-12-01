//! `GET` and `POST /api/projects/{project}/epics/{epic}/run`, `POST …/run/stop`, and
//! `PUT …/agent`. Pressing "Run now" is the consent: nothing asks again. Only the board page may
//! call the writes (the write guard refuses a call without the page's token).

use std::sync::Arc;

use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use serde::Deserialize;
use serde_json::json;

use super::brief::Mode;
use super::facts::{Run, View, gather, judge};
use super::start::{EpicAgent, StartFail, epic_agent, mode_for, start};
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::validate::EpicId;
use crate::server::AppState;
use crate::server::api::rap_bridge::provider_for_tool;
use crate::server::api::run_stop::stop_card_run;
use crate::server::request::StrictJson;
use crate::server::response::{json_response, rap_error_response};
use crate::server::store::parse_project_id;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/run",
            get(get_run).post(start_run),
        )
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/run/stop",
            post(stop_run),
        )
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/agent",
            put(set_agent),
        )
}

fn parse(raw_project: &str, raw_epic: &str) -> Result<(ProjectId, EpicId), CliError> {
    Ok((parse_project_id(raw_project)?, EpicId::normalize(raw_epic)?))
}

fn rap_failure(error: crate::rap::RapError) -> CliError {
    CliError::DatabaseError {
        reason: error.to_string(),
    }
}

/// The epic's run as the board shows it.
fn view(state: &AppState, project: &ProjectId, epic: &EpicId) -> Result<View, CliError> {
    let files = FileStore::open(&state.shared);
    let facts = gather(&files, project, epic)?;
    let row = state
        .rap
        .store
        .epic_run(project.as_str(), epic.as_str())
        .map_err(rap_failure)?;
    let agent_id = row.as_ref().and_then(|row| row.agent_id.clone());
    let anchor = row.as_ref().and_then(|row| row.anchor_task_id);
    let EpicAgent { agent, tool, .. } = epic_agent(&files, project, agent_id.as_deref())?;
    let mode = tool
        .and_then(|tool| provider_for_tool(files.shared_dir(), Some(&tool)))
        .map(mode_for);
    let run = match anchor {
        Some(task) => {
            let run = state
                .rap
                .store
                .board_run_state(project.as_str(), task)
                .map_err(rap_failure)?;
            match run.state {
                "queued" | "running" => Run::Active,
                "ended" => Run::Ended {
                    exit_code: run.exit_code,
                    stopped: run.stopped,
                },
                _ => Run::None,
            }
        }
        None => Run::None,
    };
    let (state_name, stop) = judge(&facts, agent, run);
    let remaining = facts.remaining();
    Ok(View {
        state: state_name,
        stop,
        current_task_id: (state_name == "running")
            .then(|| remaining.first().copied())
            .flatten(),
        remaining_task_ids: remaining,
        agent_id,
        anchor_task_id: anchor,
        mode: mode.as_ref().map(|mode| match mode {
            Mode::Subagents { .. } => "subagents",
            Mode::Sequential { .. } => "sequential",
        }),
        mode_reason: match mode {
            Some(Mode::Sequential { reason }) => Some(reason),
            _ => None,
        },
    })
}

async fn blocking<T: Send + 'static>(
    state: &Arc<AppState>,
    work: impl FnOnce(&AppState) -> Result<T, CliError> + Send + 'static,
) -> Result<T, CliError> {
    let state = state.clone();
    tokio::task::spawn_blocking(move || work(&state))
        .await
        .map_err(|e| CliError::DatabaseError {
            reason: format!("The epic run task failed: {e}"),
        })?
}

async fn get_run(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
) -> Response {
    let (project, epic) = match parse(&raw_project, &raw_epic) {
        Ok(pair) => pair,
        Err(error) => return rap_error_response(&error),
    };
    match blocking(&state, move |state| view(state, &project, &epic)).await {
        Ok(body) => json_response(StatusCode::OK, &body),
        Err(error) => rap_error_response(&error),
    }
}

/// Start the run, or continue the stopped one in its saved parent session. A run in progress is
/// refused, so pressing twice starts nothing twice.
async fn start_run(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
) -> Response {
    let (project, epic) = match parse(&raw_project, &raw_epic) {
        Ok(pair) => pair,
        Err(error) => return rap_error_response(&error),
    };
    let result = blocking(&state, move |state| {
        match start(state, &project, &epic) {
            Ok(_) => {}
            Err(StartFail::Cli(error)) => return Err(error),
            Err(StartFail::Rap(error)) => return Err(rap_failure(error)),
            Err(StartFail::Refused(reason)) => return Ok(Err(reason)),
        }
        state.rap.notify("epic_run", None, None);
        view(state, &project, &epic).map(Ok)
    })
    .await;
    match result {
        Ok(Ok(body)) => json_response(StatusCode::ACCEPTED, &body),
        Ok(Err(reason)) => json_response(StatusCode::CONFLICT, &json!({ "error": reason })),
        Err(error) => rap_error_response(&error),
    }
}

/// Stop the parent session. The epic's cards stay as they are; running again continues the
/// same session.
async fn stop_run(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
) -> Response {
    let (project, epic) = match parse(&raw_project, &raw_epic) {
        Ok(pair) => pair,
        Err(error) => return rap_error_response(&error),
    };
    let (p, e) = (project.clone(), epic.clone());
    let anchor = blocking(&state, move |state| {
        Ok(state
            .rap
            .store
            .epic_run(p.as_str(), e.as_str())
            .map_err(rap_failure)?
            .and_then(|row| row.anchor_task_id))
    })
    .await;
    match anchor {
        Ok(Some(task)) => {
            let _ = stop_card_run(&state, &headers, &project, task).await;
        }
        Ok(None) => {}
        Err(error) => return rap_error_response(&error),
    }
    state.rap.notify("epic_run", None, None);
    match blocking(&state, move |state| view(state, &project, &epic)).await {
        Ok(body) => json_response(StatusCode::OK, &body),
        Err(error) => rap_error_response(&error),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AgentInput {
    agent_id: Option<String>,
}

/// Assign the epic's one agent, or take it away with `null`. The cards of the epic take the
/// agent over when the run starts.
async fn set_agent(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
    StrictJson(input): StrictJson<AgentInput>,
) -> Response {
    let (project, epic) = match parse(&raw_project, &raw_epic) {
        Ok(pair) => pair,
        Err(error) => return rap_error_response(&error),
    };
    let result = blocking(&state, move |state| {
        let files = FileStore::open(&state.shared);
        gather(&files, &project, &epic)?;
        if let Some(id) = input.agent_id.as_deref()
            && !files
                .list_agents(&project)?
                .iter()
                .any(|agent| agent.id == id && agent.archived_at.is_none())
        {
            return Ok(Err(format!(
                "Agent {id} is not a live agent of this project."
            )));
        }
        state
            .rap
            .store
            .set_epic_agent(
                project.as_str(),
                epic.as_str(),
                input.agent_id.as_deref(),
                crate::clock::now().timestamp(),
            )
            .map_err(rap_failure)?;
        state.rap.notify("epic_run", None, None);
        view(state, &project, &epic).map(Ok)
    })
    .await;
    match result {
        Ok(Ok(body)) => json_response(StatusCode::OK, &body),
        Ok(Err(reason)) => (StatusCode::CONFLICT, Json(json!({ "error": reason }))).into_response(),
        Err(error) => rap_error_response(&error),
    }
}
