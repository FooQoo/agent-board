//! The project's versions, its release version, and the version tasks are planned for. Only a
//! person changes them here, so the actor is always the person.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;

use crate::business::versions::{ProjectVersions, VersionChoice};
use crate::error::CliError;
use crate::server::AppState;
use crate::server::request::StrictJson;
use crate::server::response::{json_response, runtime_error_response};
use crate::server::store::{indexed_view, parse_project_id, refresh_index, with_request_files};

fn versions_json(value: &ProjectVersions, changed: Option<bool>) -> serde_json::Value {
    let mut json = serde_json::json!({
        "versions": value.versions,
        "releaseVersion": value.release,
    });
    if let Some(changed) = changed {
        json["changed"] = changed.into();
    }
    json
}

/// `GET .../versions`: the versions and the release version, from the index.
pub(super) async fn get_versions(
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    match indexed_view(&state, &project_id) {
        Ok(view) => json_response(
            StatusCode::OK,
            &versions_json(
                &ProjectVersions {
                    versions: view.versions.clone(),
                    release: view.release_version.clone(),
                },
                None,
            ),
        ),
        Err(error) => runtime_error_response(&error),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AddVersionInput {
    name: String,
}

/// `POST .../versions`: list a version. Listing one that is listed changes nothing.
pub(super) async fn add_version(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
    StrictJson(input): StrictJson<AddVersionInput>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let result = with_request_files(&state, &headers, move |store| {
        store.add_version(&project_id, &input.name, crate::clock::now())
    })
    .await;
    versions_answer(&state, result)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReleaseVersionInput {
    /// The version to make the release version, or `null` to clear it.
    version: Option<String>,
}

/// `PUT .../versions/release`: set or clear the release version. A version that is not listed
/// is listed first.
pub(super) async fn set_release_version(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
    StrictJson(input): StrictJson<ReleaseVersionInput>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let result = with_request_files(&state, &headers, move |store| {
        store.set_release_version(&project_id, input.version.as_deref(), crate::clock::now())
    })
    .await;
    versions_answer(&state, result)
}

fn versions_answer(
    state: &AppState,
    result: Result<crate::domain::Changed<ProjectVersions>, CliError>,
) -> Response {
    match result {
        Ok(result) => {
            if result.changed {
                refresh_index(state);
            }
            json_response(
                StatusCode::OK,
                &versions_json(&result.value, Some(result.changed)),
            )
        }
        Err(error) => runtime_error_response(&error),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReleaseDocInput {
    /// The version to generate for, or `null` for the project's release version.
    version: Option<String>,
}

/// Generate the document. The answer names the version and the path in the Docs, and says
/// whether the file was created or changed. The Docs viewer opens the path as any Docs file.
pub(super) async fn generate_release_doc(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
    StrictJson(input): StrictJson<ReleaseDocInput>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    let choice = match input.version {
        Some(name) => VersionChoice::Named(name),
        None => VersionChoice::Release,
    };
    let result = with_request_files(&state, &headers, move |store| {
        store.generate_release_doc(&project_id, &choice, crate::clock::now())
    })
    .await;
    match result {
        Ok(doc) => {
            if doc.changed {
                refresh_index(&state);
            }
            json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "version": doc.version,
                    "path": doc.path,
                    "created": doc.created,
                    "changed": doc.changed,
                    "planned": doc.planned,
                    "verified": doc.verified,
                    "doneWithoutAcceptance": doc.done_unchecked,
                    "remaining": doc.remaining,
                    "moved": doc.moved,
                    "published": doc.published,
                }),
            )
        }
        Err(error) => runtime_error_response(&error),
    }
}
