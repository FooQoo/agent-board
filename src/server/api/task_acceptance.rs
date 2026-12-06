//! A person checking or unchecking one acceptance condition of a task, and recording the
//! publication of a task in a version (the one result a Done task still takes).

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;

use super::parse_task_id;
use crate::business::results::ResultInput;
use crate::domain::ResultKind;
use crate::server::AppState;
use crate::server::acceptance::{AcceptanceInput, set_project_task_acceptance};
use crate::server::request::StrictJson;
use crate::server::response::{json_response, runtime_error_response};
use crate::server::store::{parse_project_id, refresh_index, with_request_files};

/// `PUT .../tasks/{id}/acceptance/{condition}`: set one condition to `done`.
pub(super) async fn set_acceptance(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(target): Path<(String, String, String)>,
    StrictJson(input): StrictJson<AcceptanceInput>,
) -> Response {
    set_project_task_acceptance(headers, state, target, input).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PublicationInput {
    /// A version name: the body records a publication (`link` required). Without it the body
    /// delivers a result, optionally against a result plan.
    published: Option<String>,
    link: Option<String>,
    /// Required, except that a delivery against `plan` defaults to the plan's content.
    #[serde(default)]
    summary: String,
    title: Option<String>,
    key: Option<String>,
    /// A result plan ID (`RP-<n>`) of the task this result delivers.
    plan: Option<String>,
    /// Marks the result final (implied by a final plan).
    #[serde(default, rename = "final")]
    is_final: bool,
}

/// `POST .../tasks/{id}/results`: record a publication or a delivery of a plan and answer
/// `{task, result, created}`; `created` is false when the same record already existed.
pub(super) async fn record_publication(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_id)): Path<(String, String)>,
    StrictJson(input): StrictJson<PublicationInput>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let id = match parse_task_id(&raw_id) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    let result = with_request_files(&state, &headers, move |store| {
        store.add_result(
            &project_id,
            id,
            ResultInput {
                kind: if input.is_final {
                    ResultKind::Final
                } else {
                    ResultKind::Progress
                },
                title: input.title,
                summary: input.summary,
                link: input.link,
                images: Vec::new(),
                key: input.key,
                published: input.published,
                plan: input.plan,
            },
            crate::clock::now(),
        )
    })
    .await;
    match result {
        Ok(recorded) => {
            if recorded.created {
                refresh_index(&state);
            }
            let status = if recorded.created {
                StatusCode::CREATED
            } else {
                StatusCode::OK
            };
            json_response(
                status,
                &serde_json::json!({
                    "task": recorded.task,
                    "result": recorded.result,
                    "created": recorded.created,
                    "remainingPlans": recorded.remaining_plans,
                }),
            )
        }
        Err(error) => runtime_error_response(&error),
    }
}
