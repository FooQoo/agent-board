use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::routing::{get, post};

use super::runtime_bridge::{board_task_run_state, run_board_task};
use crate::server::AppState;

pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .merge(crate::server::epic_run::routes())
        .merge(super::worktree_settings::routes())
        .merge(super::worktrees::routes())
        .route(
            "/api/projects/{project_id}/tasks/{id}/run",
            post(run_board_task).get(board_task_run_state),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/run/stop",
            post(super::run_stop::stop_board_run),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/run/log",
            get(super::run_log::run_log),
        )
}

pub(super) fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}
