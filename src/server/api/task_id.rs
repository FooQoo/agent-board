//! The task ID in a route's URL.

use axum::http::StatusCode;
use axum::response::Response;

use crate::server::response::error_response;

/// A task ID from the URL, read the same way by every route: a positive whole number. One that
/// cannot be a task (not a number, zero, or negative) is `task_not_found`.
pub(crate) fn parse_task_id(raw: &str) -> Result<i64, Box<Response>> {
    match raw.parse::<i64>() {
        Ok(id) if id > 0 => Ok(id),
        _ => Err(Box::new(error_response(
            StatusCode::NOT_FOUND,
            "task_not_found",
            "task not found.",
            "Task ID is invalid.",
        ))),
    }
}
