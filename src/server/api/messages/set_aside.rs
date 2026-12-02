//! `POST …/messages/{id}/set-aside`: a person takes a message off the lists of the Messages
//! screen.
//!
//! A question is set aside only once it is over (or its answer waits for an agent). A request is
//! set aside whatever became of it, and what is still going on ends first:
//!
//! - an open request is withdrawn, so no agent picks it up;
//! - a plan that waits to start is canceled, and one that runs is interrupted, so it ends as
//!   stopped; the cards and the epic it made stay on the board;
//! - a request that is over is only set aside.
//!
//! The state is read on the server each time, so a repeat, or a plan that ends by itself in the
//! meantime, has no second effect. A stop that fails sets nothing aside and answers 409 with the
//! reason, so the person can try again.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};

use super::super::request_run::stop_owner_run;
use crate::domain::{Actor, ProjectId};
use crate::error::CliError;
use crate::file_store::qa::{MessageView, PlanState, RequestStatus};
use crate::runtime::RunOwner;
use crate::server::AppState;
use crate::server::response::{json_response, runtime_error_response};
use crate::server::store::{parse_project_id, refresh_index, with_files, with_request_files};

async fn read(state: &AppState, project: &ProjectId, id: &str) -> Result<MessageView, CliError> {
    let (project, id) = (project.clone(), id.to_owned());
    with_files(state, move |store| store.message(&project, &id)).await
}

/// Withdraws the request if it is still open. Whether this call withdrew it; one an agent
/// accepted in the meantime is left as it is.
async fn withdraw_if_open(
    state: &AppState,
    headers: &HeaderMap,
    project: &ProjectId,
    id: &str,
) -> Result<bool, CliError> {
    let (project, id) = (project.clone(), id.to_owned());
    let result = with_request_files(state, headers, move |store| {
        store.withdraw_message(&project, &id, Actor::Human, crate::clock::now())
    })
    .await;
    match result {
        Ok(changed) => {
            if changed.changed {
                refresh_index(state);
            }
            Ok(changed.changed)
        }
        Err(CliError::MessageClosed { .. }) => Ok(false),
        Err(error) => Err(error),
    }
}

pub(in crate::server::api) async fn message_set_aside(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, id)): Path<(String, String)>,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(project) => project,
        Err(error) => return runtime_error_response(&error),
    };
    let mut withdrawn = false;
    let mut stopped = false;
    match read(&state, &project, &id).await {
        Err(error) => return runtime_error_response(&error),
        Ok(MessageView::Question(_)) => {}
        Ok(MessageView::Request(request)) => {
            if request.status == RequestStatus::Open {
                match withdraw_if_open(&state, &headers, &project, &id).await {
                    Ok(done) => withdrawn = done,
                    Err(error) => return runtime_error_response(&error),
                }
            }
            // Read again: a request that was open may have been accepted for a plan meanwhile.
            let planning = match read(&state, &project, &id).await {
                Ok(MessageView::Request(r)) => r
                    .plan
                    .as_ref()
                    .is_some_and(|plan| plan.state == PlanState::Planning),
                Ok(MessageView::Question(_)) => false,
                Err(error) => return runtime_error_response(&error),
            };
            if planning {
                let (stop_state, stop_project) = (state.clone(), project.clone());
                let owner = RunOwner::Request(id.clone());
                let outcome = tokio::task::spawn_blocking(move || {
                    stop_owner_run(&stop_state, &stop_project, &owner)
                })
                .await;
                match outcome {
                    Ok(Ok(done)) => stopped = done,
                    Ok(Err(reason)) => {
                        return (
                            StatusCode::CONFLICT,
                            Json(serde_json::json!({ "error": reason })),
                        )
                            .into_response();
                    }
                    Err(error) => {
                        return (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(serde_json::json!({ "error": error.to_string() })),
                        )
                            .into_response();
                    }
                }
            }
        }
    }
    match with_files(&state, move |store| store.set_aside_message(&project, &id)).await {
        Ok(message) => json_response(
            StatusCode::OK,
            &serde_json::json!({
                "message": message,
                "withdrawn": withdrawn,
                "stopped": stopped,
            }),
        ),
        Err(error) => runtime_error_response(&error),
    }
}
