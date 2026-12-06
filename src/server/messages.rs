//! Messages over HTTP: reading them, answering several questions at once, sending and
//! withdrawing requests. The local board and the monitor's write endpoint save through here.

use std::path::PathBuf;
use std::sync::Arc;

use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;

use super::AppState;
use super::messages_answer::{answer_via, record_answers};
use super::response::{cli_error_with, json_response, runtime_error_response};
use super::store::{parse_project_id, refresh_index, with_request_files};
use crate::business::decisions::AnswerItem;
use crate::business::decisions::record::{AnswerVia, MessageView, QuestionStatus, QuestionView};
use crate::business::store::FileStore;
use crate::domain::Actor;
use crate::error::CliError;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AnswerInputItem {
    pub(super) question_id: String,
    #[serde(default)]
    pub(super) choice_id: Option<String>,
    #[serde(default)]
    pub(super) text: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AnswersInput {
    pub(super) answers: Vec<AnswerInputItem>,
    /// Where the person answered. Only `agboard message answer` (with the CLI secret) may
    /// name it, as `chat` or `cli`; the board's pages always record `ui`.
    #[serde(default)]
    pub(super) via: Option<AnswerVia>,
}

/// Run blocking file work against the shared folder.
async fn on_files<T: Send + 'static>(
    shared: PathBuf,
    work: impl FnOnce(FileStore) -> Result<T, CliError> + Send + 'static,
) -> Result<T, CliError> {
    tokio::task::spawn_blocking(move || work(FileStore::open(&shared)))
        .await
        .map_err(|e| CliError::DatabaseError {
            reason: format!("The file task failed: {e}"),
        })?
}

/// `GET …/messages/{id}`: one message. A question comes with its reply and the tasks that
/// refer to it; a request with its acceptance.
pub(crate) async fn message_response(shared: PathBuf, raw_project: String, id: String) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(project) => project,
        Err(error) => return runtime_error_response(&error),
    };
    let read = on_files(shared, move |store| {
        let message = store.message(&project, &id)?;
        let images = match &message {
            MessageView::Request(_) => store.message_image_names(&project, &id),
            MessageView::Question(_) => Vec::new(),
        };
        Ok((message, images))
    })
    .await;
    match read {
        // A held question is not shown to the person until sleep ends.
        Ok((held, _)) if held.state() == "held" => {
            runtime_error_response(&CliError::MessageNotFound {
                id: held.id().to_owned(),
            })
        }
        Ok((MessageView::Question(question), _)) if question.hidden(crate::clock::now()) => {
            runtime_error_response(&CliError::MessageNotFound { id: question.id })
        }
        Ok((MessageView::Question(question), _)) => {
            json_response(StatusCode::OK, &serde_json::json!({ "question": question }))
        }
        Ok((MessageView::Request(request), images)) => json_response(
            StatusCode::OK,
            &serde_json::json!({ "request": request_with_images(&request, images) }),
        ),
        Err(error) => runtime_error_response(&error),
    }
}

/// A request as the detail route returns it: its fields and `images`, the names of the pictures
/// stored with it, which `GET …/messages/{id}/attachments/{name}` serves.
pub(crate) fn request_with_images(
    request: &crate::business::decisions::record::RequestView,
    images: Vec<String>,
) -> serde_json::Value {
    let mut value = serde_json::json!(request);
    value["images"] = images.into();
    value
}

/// `GET …/messages?status=…&type=…&limit=…`: messages, newest first.
pub(crate) async fn list_response(
    shared: PathBuf,
    raw_project: String,
    status: Option<String>,
    kind: Option<String>,
    limit: Option<String>,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(project) => project,
        Err(error) => return runtime_error_response(&error),
    };
    let invalid = |field: &str, reason: &str| {
        runtime_error_response(&CliError::InvalidValue {
            field: field.into(),
            reason: reason.into(),
        })
    };
    let status = match status.as_deref().unwrap_or("open") {
        "open" => Some("open"),
        "closed" => Some("closed"),
        "withdrawn" => Some("withdrawn"),
        "all" => None,
        _ => return invalid("status", "status is open, closed, withdrawn, or all."),
    };
    let kind = match kind.as_deref() {
        None => None,
        Some(k @ ("question" | "request")) => Some(k),
        Some(_) => return invalid("type", "type is question or request."),
    };
    let limit = match limit.as_deref().map(str::parse::<usize>) {
        None => 50,
        Some(Ok(n)) if (1..=500).contains(&n) => n,
        Some(_) => return invalid("limit", "limit is a number from 1 to 500."),
    };
    match on_files(shared, move |store| store.messages(&project)).await {
        Ok(messages) => {
            let now = crate::clock::now();
            let mut picked: Vec<MessageView> = messages
                .into_iter()
                .filter(|m| m.state() != "held")
                .filter(|m| match m {
                    MessageView::Question(q) => !q.hidden(now),
                    MessageView::Request(_) => true,
                })
                .filter(|m| status.is_none_or(|s| m.state() == s))
                .filter(|m| {
                    kind.is_none_or(|k| match m {
                        MessageView::Question(_) => k == "question",
                        MessageView::Request(_) => k == "request",
                    })
                })
                .collect();
            picked.sort_by_key(|m| std::cmp::Reverse(m.number()));
            picked.truncate(limit);
            json_response(StatusCode::OK, &serde_json::json!({ "messages": picked }))
        }
        Err(error) => runtime_error_response(&error),
    }
}

/// A refusal because some questions were answered or withdrawn first: the standard error,
/// the two ID lists, and the questions as they are recorded now.
pub(super) fn conflict_response(
    store: &FileStore,
    project: &str,
    ids: &[String],
    error: &CliError,
) -> Response {
    let questions: Vec<QuestionView> = project
        .parse()
        .ok()
        .and_then(|p| store.questions(&p).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|q| ids.contains(&q.id))
        .collect();
    let of = |status: QuestionStatus| -> Vec<&str> {
        questions
            .iter()
            .filter(|q| q.status == status)
            .map(|q| q.id.as_str())
            .collect()
    };
    let recorded: Vec<&QuestionView> = questions
        .iter()
        .filter(|q| q.status != QuestionStatus::Open)
        .collect();
    cli_error_with(
        error,
        serde_json::json!({
            "questionAnswered": of(QuestionStatus::Answered),
            "questionWithdrawn": of(QuestionStatus::Withdrawn),
            "questions": recorded,
        }),
    )
}

/// `POST …/messages/answers`: a person's answers, written together or not at all.
pub(crate) async fn answer_questions(
    headers: HeaderMap,
    state: Arc<AppState>,
    raw_project: String,
    input: AnswersInput,
) -> Response {
    let via = match answer_via(input.via) {
        Ok(via) => via,
        Err(error) => return runtime_error_response(&error),
    };
    let items = input
        .answers
        .into_iter()
        .map(|a| AnswerItem {
            question_id: a.question_id,
            choice_id: a.choice_id,
            text: a.text,
            images: Vec::new(),
        })
        .collect();
    record_answers(headers, state, raw_project, items, via).await
}

/// `POST …/messages/{id}/withdraw`: a person withdraws a request.
pub(crate) async fn withdraw_message(
    headers: HeaderMap,
    state: Arc<AppState>,
    raw_project: String,
    id: String,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(project) => project,
        Err(error) => return runtime_error_response(&error),
    };
    let result = with_request_files(&state, &headers, move |store| {
        store.withdraw_message(&project, &id, Actor::Human, crate::clock::now())
    })
    .await;
    match result {
        Ok(changed) => {
            refresh_index(&state);
            let body = match changed.value {
                MessageView::Question(q) => serde_json::json!({ "question": q }),
                MessageView::Request(r) => serde_json::json!({ "request": r }),
            };
            json_response(StatusCode::OK, &body)
        }
        Err(error) => runtime_error_response(&error),
    }
}
