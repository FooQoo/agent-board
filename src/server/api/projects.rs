//! The catalog and the local-only health and notify routes.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use serde::Serialize;

use crate::business::docs::DocsRoot;
use crate::server::AppState;
use crate::server::response::{json_response, runtime_error_response};
use crate::server::store::with_files;

/// The catalog: every project by name, without tasks. Read in one transaction.
pub(super) async fn projects(State(state): State<Arc<AppState>>) -> Response {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct ListedProject<'a> {
        #[serde(flatten)]
        meta: &'a crate::domain::ProjectMeta,
        docs_path: String,
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Listed<'a> {
        projects: Vec<ListedProject<'a>>,
        catalog_version: &'a str,
    }
    match with_files(&state, |files| files.catalog()).await {
        Ok(catalog) => {
            let projects = catalog
                .projects
                .iter()
                .map(|meta| {
                    let docs = DocsRoot::of_project(&state.shared, &meta.id);
                    let docs = std::path::absolute(docs.dir()).unwrap_or(docs.dir().to_path_buf());
                    ListedProject {
                        meta,
                        docs_path: docs.to_string_lossy().into_owned(),
                    }
                })
                .collect();
            let listed = Listed {
                projects,
                catalog_version: &catalog.catalog_version,
            };
            json_response(StatusCode::OK, &listed)
        }
        Err(error) => runtime_error_response(&error),
    }
}

pub(super) async fn health() -> Response {
    #[derive(Serialize)]
    struct Health {
        ok: bool,
        pid: u32,
    }
    json_response(
        StatusCode::OK,
        &Health {
            ok: true,
            pid: std::process::id(),
        },
    )
}

/// A change was made elsewhere (the CLI). Queue a reload of every project; the
/// browsers hear about it only if a version actually changed.
pub(super) async fn notify(State(state): State<Arc<AppState>>) -> StatusCode {
    state.reloader.all();
    StatusCode::NO_CONTENT
}
