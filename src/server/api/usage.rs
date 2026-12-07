//! `GET …/tasks/{id}/usage` and `GET …/epics/{epic}/usage`: what the runs of a card, and of an
//! epic with its cards, used. Read-only; the JSON is built in `system::runs::usage::view`.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;

use super::parse_task_id;
use crate::business::store::validate::EpicId;
use crate::error::CliError;
use crate::server::AppState;
use crate::server::response::{json_response, runtime_error_response};
use crate::server::store::{indexed_view, parse_project_id, with_files};
use crate::system::runs::usage::view;

fn failed(error: impl Into<CliError>) -> Response {
    runtime_error_response(&error.into())
}

pub(super) async fn task_usage(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_id)): Path<(String, String)>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return failed(error),
    };
    let id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    let project = project_id.clone();
    if let Err(error) = with_files(&state, move |store| store.task(&project, id).map(|_| ())).await
    {
        return failed(error);
    }
    let runtime = state.clone();
    let body = tokio::task::spawn_blocking(move || {
        view::card_usage(&runtime.runtime.store, project_id.as_str(), id)
    })
    .await;
    match body {
        Ok(Ok(body)) => json_response(StatusCode::OK, &body),
        Ok(Err(error)) => failed(error),
        Err(error) => failed(CliError::DatabaseError {
            reason: format!("The usage task failed: {error}"),
        }),
    }
}

pub(super) async fn epic_usage(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return failed(error),
    };
    let epic_id = match EpicId::normalize(&raw_epic) {
        Ok(id) => id,
        Err(error) => return failed(error),
    };
    let (project, epic) = (project_id.clone(), epic_id.clone());
    if let Err(error) =
        with_files(&state, move |store| store.epic(&project, &epic).map(|_| ())).await
    {
        return failed(error);
    }
    let runtime = state.clone();
    let body = tokio::task::spawn_blocking(move || {
        let board = indexed_view(&runtime, &project_id)?;
        let cards: Vec<i64> = board
            .tasks
            .iter()
            .filter(|task| task.epic_id.as_deref() == Some(epic_id.as_str()))
            .map(|task| task.id)
            .collect();
        view::epic_usage(
            &runtime.runtime.store,
            project_id.as_str(),
            epic_id.as_str(),
            &cards,
        )
        .map_err(CliError::from)
    })
    .await;
    match body {
        Ok(Ok(body)) => json_response(StatusCode::OK, &body),
        Ok(Err(error)) => failed(error),
        Err(error) => failed(CliError::DatabaseError {
            reason: format!("The usage task failed: {error}"),
        }),
    }
}
