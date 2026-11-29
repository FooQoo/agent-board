//! The agent sessions of a project: `GET /api/projects/{id}/sessions` lists the ones that wait on
//! the board or reached it recently, and `POST /api/projects/{id}/sessions/touch` counts one.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use crate::server::AppState;
use crate::server::response::{agpj_error_response, json_response};
use crate::server::sessions::Attributes;
use crate::server::store::parse_project_id;

pub(super) async fn list_sessions(
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
) -> Response {
    match parse_project_id(&raw_project) {
        Ok(project_id) => json_response(StatusCode::OK, &state.sessions.list(&project_id)),
        Err(error) => agpj_error_response(&error),
    }
}

/// An `agpj` command or hook of an agent session reached the board: count the session for the
/// access window. The session names itself in the `X-Agpj-Session*` headers; the project is
/// the one in the headers, which must match the path. A request that names no valid session
/// changes nothing. Always 204, so a command never has a reason to fail.
pub(super) async fn touch_session(
    State(state): State<Arc<AppState>>,
    Path(raw_project): Path<String>,
    headers: HeaderMap,
) -> StatusCode {
    if let (Ok(project_id), Some(named)) = (
        parse_project_id(&raw_project),
        Attributes::from_headers(&headers),
    ) && named.project == project_id
    {
        state.sessions.touch(named);
    }
    StatusCode::NO_CONTENT
}
