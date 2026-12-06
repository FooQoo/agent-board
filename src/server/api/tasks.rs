//! Task routes: move, reorder, and the run state. The create is in `task_create`.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;

use crate::domain::{Actor, ChangeContext, Changed, Column, RunState};
use crate::error::CliError;
use crate::file_store::model::TaskView;
use crate::server::AppState;
use crate::server::request::ApiJson;
use crate::server::response::{
    cli_error_with, error_response, json_response, runtime_error_response,
};
use crate::server::store::{parse_project_id, refresh_index, with_files, with_request_files};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct MoveInput {
    task_status: Column,
    /// The status the page showed when the user chose the move. When given, a task that has
    /// moved on since is refused with `task_status_changed` and nothing is written.
    #[serde(default)]
    from_status: Option<Column>,
    #[serde(rename = "actor", default)]
    _actor: Option<serde_json::Value>,
    #[serde(default)]
    reason: String,
    /// The person confirmed the warning about open questions of a Backlog card they move.
    #[serde(default)]
    ack: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ReorderInput {
    /// The task to put the moved task before; `null` puts it at the end of the lane.
    before_id: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct AgentStateInput {
    agent_status: RunState,
    #[serde(rename = "actor", default)]
    _actor: Option<serde_json::Value>,
    #[serde(default)]
    reason: String,
}

pub(super) async fn move_task(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_id)): Path<(String, String)>,
    ApiJson(input): ApiJson<MoveInput>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let Ok(id) = raw_id.parse::<i64>() else {
        return error_response(
            StatusCode::NOT_FOUND,
            "task_not_found",
            "task not found.",
            "Task ID is invalid.",
        );
    };
    match with_request_files(&state, &headers, move |store| {
        let ctx = ChangeContext {
            actor: Actor::Human,
            reason: input.reason,
        };
        match input.from_status {
            Some(from) if input.ack => store.move_work_task_for_user_confirmed(
                &project_id,
                id,
                from,
                input.task_status,
                ctx,
                crate::clock::now(),
            ),
            Some(from) => store.move_work_task_for_user_from(
                &project_id,
                id,
                from,
                input.task_status,
                ctx,
                crate::clock::now(),
            ),
            None => store.move_work_task_for_user(
                &project_id,
                id,
                input.task_status,
                ctx,
                crate::clock::now(),
            ),
        }
    })
    .await
    {
        Ok(result) => {
            if result.changed {
                refresh_index(&state);
            }
            json_response(
                StatusCode::OK,
                &serde_json::json!({"task": result.value, "changed": result.changed}),
            )
        }
        // The page names the status the task has now, so it can show it without reading again.
        Err(error @ CliError::TaskStatusChanged { current, .. }) => {
            cli_error_with(&error, serde_json::json!({ "currentStatus": current }))
        }
        Err(error) => runtime_error_response(&error),
    }
}

pub(super) async fn reorder_task(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_id)): Path<(String, String)>,
    ApiJson(input): ApiJson<ReorderInput>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let Ok(id) = raw_id.parse::<i64>() else {
        return error_response(
            StatusCode::NOT_FOUND,
            "task_not_found",
            "task not found.",
            "Task ID is invalid.",
        );
    };
    match with_files(&state, move |store| {
        store.reorder_task(&project_id, id, input.before_id)
    })
    .await
    {
        Ok(result) => {
            if result.changed {
                refresh_index(&state);
            }
            json_response(
                StatusCode::OK,
                &serde_json::json!({"task": result.value, "changed": result.changed}),
            )
        }
        Err(error) => runtime_error_response(&error),
    }
}

pub(super) async fn set_agent_status(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_id)): Path<(String, String)>,
    ApiJson(input): ApiJson<AgentStateInput>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let Ok(id) = raw_id.parse::<i64>() else {
        return error_response(
            StatusCode::NOT_FOUND,
            "task_not_found",
            "task not found.",
            "Task ID is invalid.",
        );
    };
    match crate::runtime::run_state::is_board_managed(&state.shared, &project_id, id) {
        Ok(false) => {}
        Ok(true) => {
            return error_response(
                StatusCode::CONFLICT,
                "managed_by_board_run",
                "the board runs this task.",
                "The run state follows the board's run; stop the run to change it.",
            );
        }
        Err(error) => return runtime_error_response(&error),
    }
    match with_request_files(&state, &headers, move |store| {
        store.set_agent_status(
            &project_id,
            id,
            input.agent_status,
            ChangeContext {
                actor: Actor::Human,
                reason: input.reason,
            },
            crate::clock::now(),
        )
    })
    .await
    {
        Ok(result) => {
            if result.changed {
                refresh_index(&state);
            }
            json_response(
                StatusCode::OK,
                &serde_json::json!({"task": result.value, "changed": result.changed}),
            )
        }
        Err(error) => runtime_error_response(&error),
    }
}

/// A task as `{"task": ...}`, telling the browsers only if something changed.
pub(super) fn changed_task_response(
    state: &AppState,
    result: Result<Changed<TaskView>, CliError>,
) -> Response {
    match result {
        Ok(result) => {
            if result.changed {
                refresh_index(state);
            }
            json_response(StatusCode::OK, &serde_json::json!({"task": result.value}))
        }
        Err(error) => runtime_error_response(&error),
    }
}
