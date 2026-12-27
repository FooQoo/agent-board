//! The routes that act on this PC itself, served by the local entrance only: the connection
//! settings, the notify call of local agents, and opening a docs path. The remote router leaves
//! them out.

use std::sync::Arc;

use axum::Router;
use axum::routing::post;

use super::docs::open_docs_path;
use super::{monitor_connections, notify};
use crate::server::AppState;

pub(super) fn routes() -> Router<Arc<AppState>> {
    monitor_connections::routes()
        .route("/api/notify", post(notify))
        .merge(crate::server::lamp::local_routes())
        .route("/api/projects/{project_id}/docs/open", post(open_docs_path))
}
