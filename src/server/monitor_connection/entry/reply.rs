//! The small JSON answers of the entry.

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;

pub(super) fn json(status: StatusCode, value: &serde_json::Value) -> Response {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(Body::from(value.to_string()))
        .unwrap_or_default()
}

/// A failure in the one body every answer of the server uses.
pub(super) fn plain(status: StatusCode, code: &str, message: &str, reason: &str) -> Response {
    json(status, &crate::error::error_body(code, message, reason))
}

pub(super) fn forbidden() -> Response {
    plain(
        StatusCode::FORBIDDEN,
        "forbidden",
        "request is not allowed.",
        "not available",
    )
}

pub(super) fn session_required() -> Response {
    plain(
        StatusCode::UNAUTHORIZED,
        "session_required",
        "a session is required.",
        "enter the passcode.",
    )
}

pub(super) fn method_not_allowed(allow: &'static str) -> Response {
    let mut response = plain(
        StatusCode::METHOD_NOT_ALLOWED,
        "method_not_allowed",
        "method not allowed.",
        allow,
    );
    response
        .headers_mut()
        .insert(header::ALLOW, HeaderValue::from_static(allow));
    response
}
