//! `GET /api/projects/{project}/epics/{epic}/run/summary`: the epic's run the way the footer of a
//! run log reads it, the same shape as a card's or a request's run: its state, whether a saved
//! session can be resumed, the agent that ran it, and why it stopped.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::json;

use super::api::{blocking, parse};
use super::facts::{epic_card_facts, gather};
use crate::domain::{ProjectId, RunReason};
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::validate::EpicId;
use crate::runtime::run_state::{derive, read_facts};
use crate::runtime::{RunOwner, WorkId};
use crate::server::AppState;
use crate::server::response::{json_response, runtime_error_response};

/// Why the epic's run is not going on, as the run state's reason code: the rule a card's run
/// follows, applied to the epic standing in for the card it is working on.
fn reason(
    state: &AppState,
    project: &ProjectId,
    epic: &EpicId,
    run_key: i64,
) -> Option<&'static str> {
    let files = FileStore::open(&state.shared);
    let facts = gather(&files, project, epic).ok()?;
    let all = state
        .runtime
        .store
        .read(|connection| {
            Ok(read_facts(
                connection,
                Some(project.as_str()),
                &|_, _| None,
                &|_, _| None,
            )?)
        })
        .ok()?;
    let run = all.get(&(project.as_str().to_owned(), run_key))?;
    let now = chrono::Utc::now().timestamp();
    derive(&epic_card_facts(&facts), Some(run), now)
        .reason
        .map(RunReason::as_str)
}

fn summary(
    state: &AppState,
    project: &ProjectId,
    epic: &EpicId,
) -> Result<serde_json::Value, CliError> {
    let store = &state.runtime.store;
    let Some(row) = store
        .epic_run(project.as_str(), epic.as_str())
        .map_err(CliError::from)?
    else {
        return Ok(json!({
            "state": "none",
            "savedSession": false,
            "agentId": null,
            "reason": null,
        }));
    };
    let owner = RunOwner::Epic(row.run_key);
    let run = store
        .board_run_state_of(project.as_str(), &owner)
        .map_err(CliError::from)?;
    let mut body = serde_json::to_value(&run).unwrap_or_default();
    body["savedSession"] = matches!(
        store.board_saved_session_of(project.as_str(), &owner),
        Ok(Some(_))
    )
    .into();
    body["agentId"] = store
        .latest_run_agent_of(project.as_str(), &owner)
        .ok()
        .flatten()
        .into();
    body["reason"] = reason(state, project, epic, row.run_key).into();
    if run.state == "queued"
        && let Some(work) = run.work_id
        && let Ok(Some(limit)) = state.runtime.scheduler.queued_agent_limit(WorkId(work))
    {
        body["agentLimit"] = json!(limit);
    }
    Ok(body)
}

pub(super) async fn get_summary(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
) -> Response {
    let (project, epic) = match parse(&raw_project, &raw_epic) {
        Ok(pair) => pair,
        Err(error) => return runtime_error_response(&error),
    };
    match blocking(&state, move |state| summary(state, &project, &epic)).await {
        Ok(body) => json_response(StatusCode::OK, &body),
        Err(error) => runtime_error_response(&error),
    }
}
