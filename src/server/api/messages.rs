//! Message routes of the board: questions and requests.

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use super::notes::send_request_routed;
use crate::error::CliError;
use crate::file_store::message::MessageKind;
use crate::file_store::notify::SettledPlace;
use crate::server::AppState;
use crate::server::messages::{AnswersInput, answer_questions, list_response, withdraw_message};
use crate::server::messages_answer::answer_questions_multipart;
use crate::server::request::ApiJson;
use crate::server::response::{file_response, json_response, runtime_error_response};
use crate::server::store::{parse_project_id, with_files};

pub(super) async fn message_list(
    State(state): State<Arc<AppState>>,
    Path(project): Path<String>,
    Query(mut query): Query<HashMap<String, String>>,
) -> Response {
    let status = query.remove("status");
    let kind = query.remove("type");
    let limit = query.remove("limit");
    list_response(state.shared.clone(), project, status, kind, limit).await
}

pub(super) async fn message_answers(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(project): Path<String>,
    ApiJson(input): ApiJson<AnswersInput>,
) -> Response {
    answer_questions(headers, state, project, input).await
}

pub(super) async fn message_answers_multipart(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(project): Path<String>,
    multipart: Result<Multipart, axum::extract::multipart::MultipartRejection>,
) -> Response {
    answer_questions_multipart(headers, state, project, multipart).await
}

pub(super) async fn message_withdraw(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path((project, id)): Path<(String, String)>,
) -> Response {
    withdraw_message(headers, state, project, id).await
}

pub(super) async fn message_send_request(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(project): Path<String>,
    multipart: Result<Multipart, axum::extract::multipart::MultipartRejection>,
) -> Response {
    send_request_routed(headers, state, project, multipart).await
}

/// `GET …/messages/{id}/attachments/{name}`: an image sent with a message. The name is the
/// file name the body refers to as `attachments/<name>`.
pub(super) async fn message_attachment(
    State(state): State<Arc<AppState>>,
    Path((raw_project, id, name)): Path<(String, String, String)>,
) -> Response {
    let project_id = match parse_project_id(&raw_project) {
        Ok(id) => id,
        Err(error) => return runtime_error_response(&error),
    };
    match with_files(&state, move |store| {
        store.message_attachment(&project_id, &id, &name)
    })
    .await
    {
        Ok((media_type, bytes)) => file_response(&media_type, bytes),
        Err(error) => runtime_error_response(&error),
    }
}

/// `GET …/messages/settled?type=&limit=&cursor=`: the questions and requests that are over, newest
/// first, without the ones a person set aside, as `{messages, nextCursor, setAside}`. `setAside`
/// lists every ID set aside, so the screen can leave them out of the open list too. `type` keeps
/// questions or requests. `limit` is 1 to 50 (default 20). `cursor` is the `nextCursor` of the
/// page before, the same keyset paging as the archive; `nextCursor` is `null` on the last page.
pub(super) async fn message_settled(
    State(state): State<Arc<AppState>>,
    Path(project): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let project = match parse_project_id(&project) {
        Ok(project) => project,
        Err(error) => return runtime_error_response(&error),
    };
    let number = |key: &str, default: usize, range: std::ops::RangeInclusive<usize>| match query
        .get(key)
        .map(|value| value.parse::<usize>())
    {
        None => Ok(default),
        Some(Ok(n)) if range.contains(&n) => Ok(n),
        Some(_) => Err(CliError::InvalidValue {
            field: key.into(),
            reason: format!(
                "{key} is a number from {} to {}.",
                range.start(),
                range.end()
            ),
        }),
    };
    let limit = match number("limit", 20, 1..=50) {
        Ok(n) => n,
        Err(error) => return runtime_error_response(&error),
    };
    let after = match query.get("cursor") {
        None => None,
        Some(text) => match decode_cursor(text) {
            Some(place) => Some(place),
            None => {
                return runtime_error_response(&CliError::InvalidValue {
                    field: "cursor".into(),
                    reason: "is not a cursor from this list".into(),
                });
            }
        },
    };
    let kind = match query.get("type").map(String::as_str) {
        None => None,
        Some("question") => Some(MessageKind::Question),
        Some("request") => Some(MessageKind::Request),
        Some(_) => {
            return runtime_error_response(&CliError::InvalidValue {
                field: "type".into(),
                reason: "type is question or request.".into(),
            });
        }
    };
    let read = with_files(&state, move |store| {
        let (messages, next) = store.settled_messages(&project, kind, limit, after.as_ref())?;
        Ok((messages, next, store.set_aside_ids(&project)?))
    })
    .await;
    match read {
        Ok((messages, next, set_aside)) => json_response(
            StatusCode::OK,
            &serde_json::json!({
                "messages": messages,
                "nextCursor": next.as_ref().map(encode_cursor),
                "setAside": set_aside,
            }),
        ),
        Err(error) => runtime_error_response(&error),
    }
}

/// The opaque text a client sends back: URL-safe base64 of `<number>:<id>`.
fn encode_cursor(place: &SettledPlace) -> String {
    URL_SAFE_NO_PAD.encode(format!("{}:{}", place.number, place.id))
}

fn decode_cursor(text: &str) -> Option<SettledPlace> {
    let plain = String::from_utf8(URL_SAFE_NO_PAD.decode(text).ok()?).ok()?;
    let (number, id) = plain.split_once(':')?;
    if id.is_empty() {
        return None;
    }
    Some(SettledPlace {
        number: number.parse().ok()?,
        id: id.to_owned(),
    })
}

/// `POST …/messages/{id}/set-aside`: sets a finished message aside from the lists. The message
/// file stays. A question that waits for an answer and a request no agent accepted are refused
/// (409 `message_still_open`).
pub(super) async fn message_set_aside(
    State(state): State<Arc<AppState>>,
    Path((project, id)): Path<(String, String)>,
) -> Response {
    let project = match parse_project_id(&project) {
        Ok(project) => project,
        Err(error) => return runtime_error_response(&error),
    };
    match with_files(&state, move |store| store.set_aside_message(&project, &id)).await {
        Ok(message) => json_response(StatusCode::OK, &serde_json::json!({ "message": message })),
        Err(error) => runtime_error_response(&error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_settled_cursor_round_trips_and_a_foreign_one_is_refused() {
        let place = SettledPlace {
            number: 42,
            id: "Q-42".into(),
        };
        assert_eq!(decode_cursor(&encode_cursor(&place)), Some(place));
        for text in [
            "",
            "!!!",
            &URL_SAFE_NO_PAD.encode("x:Q-1"),
            &URL_SAFE_NO_PAD.encode("1:"),
            &URL_SAFE_NO_PAD.encode("7"),
        ] {
            assert_eq!(decode_cursor(text), None, "{text}");
        }
    }
}
