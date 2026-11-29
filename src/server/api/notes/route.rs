//! Where a request sent to a card goes. A card that waits for an answer takes the request as
//! the answer to its open question with the lowest number, or, when the person says it is a
//! different request, withdraws that question and keeps the request as a note. Any other card
//! keeps it as a note in its inbox, and a request with no card is stored as it is.

use std::sync::Arc;

use axum::extract::Multipart;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use crate::file_store::qa::AnswerVia;
use crate::file_store::{AnswerItem, SendRequestInput};
use crate::server::AppState;
use crate::server::messages_send::{IfAwaiting, RequestForm, read_request_form, store_request};
use crate::server::response::{agpj_error_response, json_response};
use crate::server::store::{parse_project_id, refresh_index, with_files, with_request_files};

/// `POST …/messages/requests`: a person sends a request, usually to a card. See the module
/// documentation for where it goes; the answer says which way it went:
///
/// - `201 {"request": …}` for a note or a plain request;
/// - `201 {"request": …, "withdrawnQuestionId": "Q-n"}` when the card waited for an answer
///   and the form said `ifAwaiting=withdraw`;
/// - `200 {"answered": {…the question…}}` when the card waited and the request became the
///   answer (no request file is written).
pub(in crate::server::api) async fn send_request_routed(
    headers: HeaderMap,
    state: Arc<AppState>,
    raw_project: String,
    multipart: Result<Multipart, axum::extract::multipart::MultipartRejection>,
) -> Response {
    let form = match read_request_form(multipart).await {
        Ok(form) => form,
        Err(response) => return response,
    };
    let (Some(task_id), Ok(project)) = (form.target, parse_project_id(&raw_project)) else {
        return store_request(headers, state, raw_project, form).await;
    };
    let waiting = {
        let project = project.clone();
        with_files(&state, move |store| {
            store.open_question_of_card(&project, task_id)
        })
        .await
    };
    match waiting {
        Ok(Some(question)) => match form.if_awaiting {
            IfAwaiting::Answer => answer(headers, state, project, question.id, form).await,
            IfAwaiting::Withdraw => withdraw(headers, state, project, question.id, form).await,
        },
        Ok(None) => store_request(headers, state, raw_project, form).await,
        Err(error) => agpj_error_response(&error),
    }
}

async fn answer(
    headers: HeaderMap,
    state: Arc<AppState>,
    project: crate::domain::ProjectId,
    question_id: String,
    form: RequestForm,
) -> Response {
    let result = with_request_files(&state, &headers, move |store| {
        store.answer_questions(
            &project,
            vec![AnswerItem {
                question_id,
                choice_id: None,
                text: Some(form.text),
                images: form.images,
            }],
            AnswerVia::Ui,
            crate::clock::now(),
        )
    })
    .await;
    match result {
        Ok(mut questions) => {
            refresh_index(&state);
            json_response(
                StatusCode::OK,
                &serde_json::json!({ "answered": questions.pop() }),
            )
        }
        Err(error) => agpj_error_response(&error),
    }
}

async fn withdraw(
    headers: HeaderMap,
    state: Arc<AppState>,
    project: crate::domain::ProjectId,
    question_id: String,
    form: RequestForm,
) -> Response {
    let result = with_request_files(&state, &headers, move |store| {
        // The request is stored first: a card that is Done refuses it, and then the question
        // is left as it was.
        let request = store.send_request(
            &project,
            SendRequestInput {
                text: form.text,
                images: form.images,
                target: form.target,
            },
            crate::clock::now(),
        )?;
        store.withdraw_question_for_note(&project, &question_id, crate::clock::now())?;
        Ok((request, question_id))
    })
    .await;
    match result {
        Ok((request, question_id)) => {
            refresh_index(&state);
            json_response(
                StatusCode::CREATED,
                &serde_json::json!({ "request": request, "withdrawnQuestionId": question_id }),
            )
        }
        Err(error) => agpj_error_response(&error),
    }
}
