//! The routes that act on this PC itself, served by the local entrance only: the connection
//! settings, the notify call of local agents, and opening a docs path. The remote router leaves
//! them out.

use std::sync::Arc;

use axum::Router;
use axum::routing::{get, post};

use super::agents::issue_connect_code;
use super::docs::open_docs_path;
use super::sessions::{list_sessions, touch_session};
use super::{monitor_connections, notify};
use crate::server::AppState;

pub(super) fn routes() -> Router<Arc<AppState>> {
    monitor_connections::routes()
        .route("/api/notify", post(notify))
        .route(
            "/api/projects/{project_id}/agents/{agent_id}/connect-code",
            post(issue_connect_code),
        )
        .route(
            "/api/projects/{project_id}/sessions/touch",
            post(touch_session),
        )
        .route("/api/projects/{project_id}/docs/open", post(open_docs_path))
}

/// The session listing route, served on both local and remote routers.
pub(super) fn session_routes() -> Router<Arc<AppState>> {
    Router::new().route("/api/projects/{project_id}/sessions", get(list_sessions))
}
