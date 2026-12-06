//! The task create route: the same create as the command line's `add`, in one save.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;

use super::task_edit::create_description;
use crate::business::store::frontmatter::{AcceptanceItem, ResultPlan};
use crate::business::store::validate::EpicId;
use crate::business::tasks::TaskCreate;
use crate::business::versions::VersionChoice;
use crate::domain::{Actor, Assignee, Column, Draft, NewTask, validate_version_name};
use crate::server::AppState;
use crate::server::request::ApiJson;
use crate::server::response::{json_response, runtime_error_response};
use crate::server::store::{parse_project_id, refresh_index, with_request_files};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CreateTaskInput {
    title: String,
    /// The whole TASK.md text, frontmatter included. Not combined with `body` or `acceptance`.
    #[serde(default)]
    description: Option<String>,
    /// The body without its frontmatter, and the conditions the server writes into it.
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    acceptance: Option<Vec<AcceptanceItem>>,
    /// The planned results; an `id` left out is assigned by the server.
    #[serde(default)]
    result_plans: Option<Vec<ResultPlan>>,
    assignee: Assignee,
    /// `"human"` creates a person's draft.
    #[serde(default)]
    draft: Option<Draft>,
    /// The epic the task starts in, set in the same save.
    #[serde(default)]
    epic_id: Option<String>,
    /// A version the project lists, planned in the same save.
    #[serde(default)]
    planned_version: Option<String>,
    #[serde(rename = "actor", default)]
    _actor: Option<serde_json::Value>,
}

pub(super) async fn create_task(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
    ApiJson(input): ApiJson<CreateTaskInput>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let description = match create_description(
        input.description,
        input.body,
        input.acceptance,
        input.result_plans,
    ) {
        Ok(description) => description,
        Err(error) => return runtime_error_response(&error),
    };
    let epic = match input.epic_id.as_deref().map(EpicId::normalize).transpose() {
        Ok(epic) => epic,
        Err(error) => return runtime_error_response(&error),
    };
    let plan = match input
        .planned_version
        .as_deref()
        .map(validate_version_name)
        .transpose()
    {
        Ok(plan) => plan.map(VersionChoice::Named),
        Err(error) => return runtime_error_response(&error),
    };
    // The same create as the command line's `add`, in one save.
    match with_request_files(&state, &headers, move |store| {
        store.create_task_with(
            &project_id,
            TaskCreate {
                task: NewTask {
                    title: input.title,
                    description,
                    assignee: input.assignee,
                    actor: Actor::Human,
                    draft: input.draft,
                },
                lane: Column::Todo,
                epic,
                plan,
            },
            crate::clock::now(),
        )
    })
    .await
    {
        Ok(task) => {
            refresh_index(&state);
            json_response(StatusCode::CREATED, &serde_json::json!({"task": task}))
        }
        Err(error) => runtime_error_response(&error),
    }
}
