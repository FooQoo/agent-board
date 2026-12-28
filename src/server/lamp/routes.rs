//! The Lamp routes: the reads every entrance serves, and the local event route.

use std::sync::Arc;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use super::STREAM_PATH;
use crate::domain::lamp::Event;
use crate::server::AppState;

/// The most one post of events may carry.
const MAX_BODY: usize = 16 * 1024;

/// `GET /api/lamp/sessions` and `GET /api/lamp/stream`: on the local and the remote entrance.
pub(crate) fn read_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/lamp/sessions", get(sessions))
        .route(STREAM_PATH, get(stream))
}

/// `POST /api/lamp/events`: on the local entrance only, from the hook on this PC.
pub(crate) fn local_routes() -> Router<Arc<AppState>> {
    Router::new().route(
        crate::foundation::local_server::LAMP_EVENTS_PATH,
        post(events).layer(DefaultBodyLimit::max(MAX_BODY)),
    )
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    Many(Vec<Event>),
    One(Box<Event>),
}

/// 204 when every event was usable, 400 otherwise. The `Json` extractor refuses a body that is
/// not declared as JSON (415) or does not parse (400/422).
async fn events(State(state): State<Arc<AppState>>, Json(body): Json<OneOrMany>) -> StatusCode {
    let events = match body {
        OneOrMany::Many(events) => events,
        OneOrMany::One(event) => vec![*event],
    };
    // A chat that works keeps an automatic server running.
    state.activity.touch();
    if state.lamp.apply(&events) {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::BAD_REQUEST
    }
}

async fn sessions(State(state): State<Arc<AppState>>) -> Response {
    (
        [(header::CONTENT_TYPE, "application/json")],
        state.lamp.snapshot(),
    )
        .into_response()
}

async fn stream(State(state): State<Arc<AppState>>) -> Response {
    // The stream is use for as long as it is open, so an automatic server keeps running.
    let hold = state.activity.open_stream(true);
    state.lamp.stream(hold).into_response()
}
