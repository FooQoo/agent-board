//! The Docs routes of the board router: the tree, a file, an image, and opening
//! the folder or a file in the computer's own apps. The board only reads the Docs.
//! They are not on remote access's router. Each handler checks its input
//! and hands the work to `crate::business::docs`.

mod assets;
mod file_get;
mod open;
mod tree;

use axum::response::Response;
use serde::Deserialize;

use crate::error::CliError;
use crate::server::response::runtime_error_response;

pub(super) use assets::get_docs_asset;
pub(super) use file_get::get_docs_file;
pub(super) use open::open_docs_path;
pub(super) use tree::get_docs_tree;

use std::sync::Arc;

use axum::Router;
use axum::routing::get;

use crate::server::AppState;

/// The read routes of the Docs: the tree, a file, an image, and the sandbox page that shows them.
pub(super) fn read_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/docs-sandbox", get(super::pages::docs_sandbox))
        .route(
            "/docs-sandbox/{name}",
            get(super::pages::docs_sandbox_asset),
        )
        .route("/api/projects/{project_id}/docs/tree", get(get_docs_tree))
        .route("/api/projects/{project_id}/docs/file", get(get_docs_file))
        .route(
            "/api/projects/{project_id}/docs/assets",
            get(get_docs_asset),
        )
}

/// `?path=` of the file and image routes.
#[derive(Deserialize)]
pub(super) struct PathQuery {
    path: Option<String>,
}

impl PathQuery {
    pub(super) fn path(&self) -> &str {
        self.path.as_deref().unwrap_or("")
    }
}

fn failure(error: CliError) -> Box<Response> {
    Box::new(runtime_error_response(&error))
}
