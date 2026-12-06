//! Epics: list, read, create, update, delete, and the text helpers that write
//! a file from its body and conditions.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use crate::business::store::frontmatter::{self, AcceptanceItem};
use crate::business::store::model::{EpicUpdate, NewEpic};
use crate::business::store::validate::{self, EpicId};
use crate::domain::{Changed, Draft};
use crate::error::CliError;
use crate::server::AppState;
use crate::server::request::{ApiJson, StrictJson};
use crate::server::response::{json_response, runtime_error_response};
use crate::server::store::{indexed_view, parse_project_id, refresh_index, with_files};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CreateEpicInput {
    id: String,
    name: String,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    draft: Option<Draft>,
    /// The whole EPIC.md text, frontmatter included. Not combined with `body`.
    #[serde(default)]
    document: Option<String>,
    #[serde(default)]
    body: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct EpicPatchInput {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    color: Option<String>,
    /// `"human"` or `null` sets or clears a person's draft . An absent field keeps the draft.
    #[serde(default, deserialize_with = "super::draft_wire::present_draft")]
    draft: Option<Option<Draft>>,
    #[serde(default)]
    document: Option<String>,
    #[serde(default)]
    body: Option<String>,
    /// The task order of the epic as waves. Replaces the stored order.
    #[serde(default)]
    waves: Option<Vec<Vec<i64>>>,
}

/// The error for giving a whole file and its parts in one request.
pub(super) fn whole_or_parts() -> CliError {
    CliError::InvalidValue {
        field: "body".into(),
        reason: "Give either the whole text or body fields, not both.".into(),
    }
}

/// The text of a file written from a body and conditions. A part that is not
/// given keeps what the file has now; the frontmatter's other keys stay.
pub(super) fn compose_text(
    original: &str,
    current_body: &str,
    body: Option<String>,
    acceptance: Option<Vec<AcceptanceItem>>,
) -> Result<String, CliError> {
    let body = body.unwrap_or_else(|| current_body.to_string());
    frontmatter::compose(original, &body, acceptance.as_deref()).map_err(|defect| {
        CliError::InvalidValue {
            field: defect.field,
            reason: defect.reason,
        }
    })
}

/// The whole text for a new file: the given text, or one written from parts
/// over the template. `None` means the store writes its template.
pub(super) fn whole_text(
    given: Option<String>,
    body: Option<String>,
    acceptance: Option<Vec<AcceptanceItem>>,
    template: impl FnOnce() -> String,
) -> Result<Option<String>, CliError> {
    if body.is_none() && acceptance.is_none() {
        return Ok(given);
    }
    if given.is_some() {
        return Err(whole_or_parts());
    }
    compose_text(&template(), "", body, acceptance).map(Some)
}

pub(super) fn parse_epic_id(raw: &str) -> Result<EpicId, CliError> {
    raw.parse()
}

pub(super) async fn list_epics(
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    match indexed_view(&state, &project_id) {
        Ok(view) => json_response(StatusCode::OK, &serde_json::json!({"epics": view.epics})),
        Err(error) => runtime_error_response(&error),
    }
}

pub(super) async fn get_epic(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let epic_id = match parse_epic_id(&raw_epic) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    match with_files(&state, move |store| store.epic(&project_id, &epic_id)).await {
        Ok(epic) => json_response(StatusCode::OK, &serde_json::json!({"epic": epic})),
        Err(error) => runtime_error_response(&error),
    }
}

pub(super) async fn create_epic(
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
    ApiJson(input): ApiJson<CreateEpicInput>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let document = match whole_text(
        input.document,
        input.body,
        None,
        validate::document_template,
    ) {
        Ok(document) => document,
        Err(error) => return runtime_error_response(&error),
    };
    let new = NewEpic {
        id: input.id,
        name: input.name,
        color: input.color,
        draft: input.draft,
        document,
    };
    match with_files(&state, move |store| {
        store.create_epic(&project_id, new, crate::clock::now())
    })
    .await
    {
        Ok(epic) => {
            refresh_index(&state);
            json_response(StatusCode::CREATED, &serde_json::json!({"epic": epic}))
        }
        Err(error) => runtime_error_response(&error),
    }
}

/// Delete an epic. Refused with `epic_open_ended` for BUG and ENHANCEMENT, and
/// with `epic_in_use` while any task, archived ones included, names it; nothing
/// is changed then.
pub(super) async fn delete_epic(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let epic_id = match parse_epic_id(&raw_epic) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let (project, epic) = (project_id.clone(), epic_id.clone());
    match with_files(&state, move |store| {
        store.delete_epic(&project_id, &epic_id)
    })
    .await
    {
        Ok(()) => {
            // The epic's run goes with it: a new epic with the same ID starts with no saved
            // session, log, or worktree of this one. The run-state sweep lets go of it too, the
            // same way for an epic deleted from the command line (see `finished_runs`), so a
            // failure here is only logged.
            if let Err(error) = state
                .runtime
                .store
                .release_epic_run(project.as_str(), epic.as_str())
            {
                eprintln!(
                    "run states: letting go of the run of epic {} failed: {error}",
                    epic.as_str()
                );
            }
            refresh_index(&state);
            StatusCode::NO_CONTENT.into_response()
        }
        Err(error) => runtime_error_response(&error),
    }
}

pub(super) async fn update_epic(
    State(state): State<Arc<AppState>>,
    Path((raw_project, raw_epic)): Path<(String, String)>,
    StrictJson(input): StrictJson<EpicPatchInput>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let epic_id = match parse_epic_id(&raw_epic) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    match with_files(&state, move |store| {
        let waves = input.waves;
        // Refuse bad waves before anything is written, so a rejected request changes nothing.
        if let Some(waves) = &waves {
            frontmatter::validate_waves(waves).map_err(|d| CliError::InvalidValue {
                field: d.field,
                reason: d.reason,
            })?;
        }
        let document = if input.body.is_some() {
            if input.document.is_some() {
                return Err(whole_or_parts());
            }
            let current = store.epic(&project_id, &epic_id)?;
            Some(compose_text(
                &current.document,
                &current.body,
                input.body,
                None,
            )?)
        } else {
            input.document
        };
        let update = EpicUpdate {
            name: input.name,
            color: input.color,
            draft: input.draft,
            document,
            refuse_if_draft: false,
        };
        let now = crate::clock::now();
        let mut result = store.update_epic(&project_id, &epic_id, update, now)?;
        if let Some(order) = waves {
            let ordered = store.set_epic_waves(&project_id, &epic_id, &order, false, now)?;
            result = Changed {
                value: ordered.value,
                changed: result.changed || ordered.changed,
            };
        }
        Ok(result)
    })
    .await
    {
        Ok(Changed { value, changed }) => {
            if changed {
                refresh_index(&state);
            }
            json_response(
                StatusCode::OK,
                &serde_json::json!({"epic": value, "changed": changed}),
            )
        }
        Err(error) => runtime_error_response(&error),
    }
}
