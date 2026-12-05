//! The layer that writes the reason of an error answer in the board's saved language.
//!
//! Handlers build their reasons in English. A page of a board saved in Japanese gets the reason
//! of a refusal in Japanese: the `reason` of `{"error": {…}}`. The `agboard` command and an
//! orchestrator keep the English an agent reads, and the codes and the other fields are never
//! changed.

use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::extract::{Request, State};
use axum::http::{HeaderMap, header};
use axum::middleware::Next;
use axum::response::Response;
use serde_json::Value;

use crate::foundation::lang::Lang;
use crate::server::AppState;
use crate::server::refusal_text::localize;

/// The largest error answer the layer reads; a larger one is passed on as it is.
const MAX_ERROR_BODY: usize = 256 * 1024;

/// The language the refusals of a request are written in. A browser's request, which carries
/// `Sec-Fetch-Site`, gets the board's saved language. The `agboard` command, an orchestrator, and
/// any other program get English, the language an agent reads.
pub(crate) fn response_lang(state: &AppState, headers: &HeaderMap) -> Lang {
    if !from_page(headers) {
        return Lang::En;
    }
    crate::foundation::lang::saved_lang(&state.shared)
}

/// Whether a browser page sent the request, rather than a program.
fn from_page(headers: &HeaderMap) -> bool {
    headers.contains_key("sec-fetch-site")
        && !headers.contains_key(crate::server::cli_secret::HEADER)
        && !headers.contains_key(super::super::orchestrator_scope::HEADER)
}

/// Rewrites the reason of a JSON error answer when the page's language is Japanese.
pub(in crate::server::api) async fn localize_refusals(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    let page = from_page(request.headers());
    let response = next.run(request).await;
    let failed = response.status().is_client_error() || response.status().is_server_error();
    if !page || !failed {
        return response;
    }
    let json = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"));
    if !json {
        return response;
    }
    let lang = crate::foundation::lang::saved_lang(&state.shared);
    if lang == Lang::En {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_ERROR_BODY).await else {
        parts.headers.remove(header::CONTENT_LENGTH);
        return Response::from_parts(parts, Body::empty());
    };
    let Some(rewritten) = rewrite(&bytes, lang) else {
        return Response::from_parts(parts, Body::from(bytes));
    };
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, Body::from(rewritten))
}

/// The body with its reason in `lang`, or `None` when nothing changes.
fn rewrite(bytes: &[u8], lang: Lang) -> Option<Vec<u8>> {
    let mut value: Value = serde_json::from_slice(bytes).ok()?;
    let slot = value.get_mut("error")?.get_mut("reason")?;
    let Value::String(reason) = slot else {
        return None;
    };
    let localized = localize(reason, lang);
    if localized == *reason {
        return None;
    }
    *slot = Value::String(localized);
    serde_json::to_vec(&value).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rewritten(body: Value) -> Option<Value> {
        let bytes = serde_json::to_vec(&body).unwrap();
        rewrite(&bytes, Lang::Ja).map(|b| serde_json::from_slice(&b).unwrap())
    }

    #[test]
    fn the_reason_of_a_standard_error_is_written_in_japanese() {
        let body = serde_json::json!({"error": {
            "code": "task_status_changed",
            "message": "task 3 was moved.",
            "reason": "Another change moved the task first. Check its current status and move it again.",
        }, "currentStatus": "done"});
        let out = rewritten(body).unwrap();
        assert_eq!(out["error"]["code"], "task_status_changed");
        assert_eq!(out["error"]["message"], "task 3 was moved.");
        assert_eq!(out["currentStatus"], "done");
        assert_eq!(
            out["error"]["reason"],
            "別の変更が先にタスクを移動しました。今の状態を確かめて、もう一度移動してください。"
        );
    }

    #[test]
    fn a_refused_run_is_written_in_japanese() {
        let body = serde_json::json!({"error": {
            "code": "blocked_by_order",
            "message": "the request was refused.",
            "reason": "This task is already running.",
        }, "blockedBy": 3});
        let out = rewritten(body).unwrap();
        assert_eq!(out["error"]["reason"], "このタスクはすでに実行中です。");
        assert_eq!(out["error"]["code"], "blocked_by_order");
        assert_eq!(out["blockedBy"], 3);
    }

    #[test]
    fn an_unknown_reason_is_left_alone() {
        let body = serde_json::json!({"error": {"code": "conflict", "message": "m", "reason": "fatal: not a git repository"}});
        assert!(rewritten(body).is_none());
        assert!(rewrite(b"not json", Lang::Ja).is_none());
    }
}
