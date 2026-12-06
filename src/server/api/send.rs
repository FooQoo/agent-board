//! Sending a plan from the Backlog to Todo: one card, a selection, or the cards of an epic. Only
//! a person sends, so the actor is always the person. One card goes alone, through the same
//! send as the command line's `mv <id> todo`; a selection takes the rest of each card's epic.

use std::sync::Arc;

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::post;
use serde::Deserialize;

use super::epics::parse_epic_id;
use super::parse_task_id;
use crate::business::tasks::GroupSent;
use crate::domain::{Actor, ChangeContext, Changed};
use crate::error::CliError;
use crate::server::AppState;
use crate::server::request::StrictJson;
use crate::server::response::{json_response, runtime_error_response};
use crate::server::store::{parse_project_id, refresh_index, with_request_files};

/// The routes that send Backlog cards to Todo.
pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/projects/{project_id}/tasks/send", post(send_tasks))
        .route(
            "/api/projects/{project_id}/tasks/{id}/send",
            post(send_task),
        )
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/send",
            post(send_epic),
        )
}

/// `ack` confirms the warning about an open question.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SendTaskInput {
    #[serde(default)]
    ack: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SendEpicInput {
    /// Only these cards; all the Backlog cards of the epic when absent.
    #[serde(default)]
    task_ids: Option<Vec<i64>>,
    #[serde(default)]
    ack: bool,
    /// Why the cards go; checked as the command line's `--reason` is.
    #[serde(default)]
    reason: String,
}

/// Send one Backlog card to Todo.
pub(super) async fn send_task(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_id)): Path<(String, String)>,
    StrictJson(input): StrictJson<SendTaskInput>,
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
        let ctx = ChangeContext {
            actor: Actor::Human,
            reason: String::new(),
        };
        let sent = store.send_task(&project_id, id, &ctx, input.ack, crate::clock::now())?;
        let mut task = sent.value;
        crate::system::runs::state::view::put_on_task(store.shared_dir(), &project_id, &mut task);
        Ok(Changed {
            value: task,
            changed: sent.changed,
        })
    })
    .await;
    match result {
        Ok(sent) => {
            if sent.changed {
                refresh_index(&state);
            }
            let moved: Vec<i64> = if sent.changed {
                vec![sent.value.id]
            } else {
                Vec::new()
            };
            json_response(
                StatusCode::OK,
                &serde_json::json!({"task": sent.value, "sent": moved, "changed": sent.changed}),
            )
        }
        Err(error) => runtime_error_response(&error),
    }
}

/// The cards that went to Todo, with how many each epic had.
fn group_json(sent: &GroupSent, changed: bool) -> serde_json::Value {
    serde_json::json!({
        "sent": sent.sent,
        "epics": sent.epics.iter().map(|e| serde_json::json!({"epicId": e.epic_id, "count": e.count})).collect::<Vec<_>>(),
        "changed": changed,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SendTasksInput {
    task_ids: Vec<i64>,
    #[serde(default)]
    ack: bool,
}

/// Send several Backlog cards to Todo in one save, each with the other Backlog cards of its epic.
/// The answer lists every card that moved, the ones asked for and the ones that came along.
pub(super) async fn send_tasks(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
    StrictJson(input): StrictJson<SendTasksInput>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    if input.task_ids.is_empty() {
        return runtime_error_response(&CliError::InvalidValue {
            field: "taskIds".into(),
            reason: "Give at least one card.".into(),
        });
    }
    let result = with_request_files(&state, &headers, move |store| {
        store.send_tasks_with_epics(&project_id, &input.task_ids, input.ack, crate::clock::now())
    })
    .await;
    match result {
        Ok(result) => {
            if result.changed {
                refresh_index(&state);
            }
            json_response(StatusCode::OK, &group_json(&result.value, result.changed))
        }
        Err(error) => runtime_error_response(&error),
    }
}

/// Send the Backlog cards of an epic to Todo in one save.
pub(super) async fn send_epic(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
    StrictJson(input): StrictJson<SendEpicInput>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let epic_id = match parse_epic_id(&raw_epic) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let result = with_request_files(&state, &headers, move |store| {
        store.send_epic(
            &project_id,
            &epic_id,
            input.task_ids.as_deref(),
            Actor::Human,
            input.ack,
            &input.reason,
            crate::clock::now(),
        )
    })
    .await;
    match result {
        Ok(result) => {
            if result.changed {
                refresh_index(&state);
            }
            json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "epic": result.value.epic,
                    "sent": result.value.sent,
                    "changed": result.changed,
                }),
            )
        }
        Err(error) => runtime_error_response(&error),
    }
}
