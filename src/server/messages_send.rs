//! Sending a request over HTTP: a multipart body with the text and its images.

use std::sync::Arc;

use axum::extract::Multipart;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use super::AppState;
use super::api::request_plan;
use super::messages::{AnswersInput, record_answers};
use super::response::{json_response, rap_error_response};
use super::store::{parse_project_id, refresh_index, with_request_files};
use crate::error::CliError;
use crate::file_store::{AnswerItem, RequestImage, SendRequestInput};

/// A request as the form carries it.
pub(crate) struct RequestForm {
    pub text: String,
    /// The card the request is a note for.
    pub target: Option<i64>,
    pub images: Vec<RequestImage>,
    /// Start the planning session of a request that has no card.
    pub plan: bool,
    /// Override the planning default for this request.
    pub agent_id: Option<String>,
    /// With `plan`: the planning session makes one small card in Todo and the board starts it.
    pub implement: bool,
    /// What to do when the card waits for an answer: `answer` (the default) or `withdraw`.
    pub if_awaiting: IfAwaiting,
    /// Stop the run of the target card first. The text is then optional: when given it is kept
    /// as a note for the card, and the stopped session takes it when it is resumed.
    pub stop: bool,
}

/// What a request sent to a card that waits for an answer means.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum IfAwaiting {
    /// It is the free-text answer to the card's open question.
    #[default]
    Answer,
    /// It is a different request: the open question is withdrawn.
    Withdraw,
}

/// Read the multipart body of `POST …/messages/requests`: a `text` part, an optional
/// `targetTaskId` part (the card the request is a note for), an optional `plan` part (`true`
/// starts the planning session of a request without a card), an optional `agentId` part
/// (with `plan`, selects the agent for that session), an optional `implement` part
/// (`true`, with `plan`: the session makes one small Todo card and the board starts it), an optional `ifAwaiting` part
/// (`answer` or `withdraw`), an optional `stop` part (`true` stops the run of the target card
/// first), and any number of image parts (`images`), each stored as
/// `attachments/<file name>`.
pub(crate) async fn read_request_form(
    multipart: Result<Multipart, axum::extract::multipart::MultipartRejection>,
) -> Result<RequestForm, Response> {
    let Ok(mut multipart) = multipart else {
        return Err(invalid_body("The body must be multipart/form-data."));
    };
    let mut text = None;
    let mut target = None;
    let mut if_awaiting = None;
    let mut plan = false;
    let mut agent_id = None;
    let mut implement = false;
    let mut stop = false;
    let mut images = Vec::new();
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(_) => return Err(invalid_body("The multipart body could not be read.")),
        };
        let name = field.name().unwrap_or_default().to_owned();
        let file_name = field.file_name().map(str::to_owned);
        let Ok(bytes) = field.bytes().await else {
            return Err(invalid_body("A multipart part could not be read."));
        };
        match (name.as_str(), file_name) {
            ("text", None) => match String::from_utf8(bytes.to_vec()) {
                Ok(value) if text.is_none() => text = Some(value),
                _ => return Err(invalid_body("text is sent once, as UTF-8.")),
            },
            ("targetTaskId", None) => {
                match std::str::from_utf8(&bytes)
                    .ok()
                    .and_then(|v| v.trim().parse::<i64>().ok())
                {
                    Some(id) if target.is_none() => target = Some(id),
                    _ => return Err(invalid_body("targetTaskId is sent once, as a card number.")),
                }
            }
            ("ifAwaiting", None) => match (std::str::from_utf8(&bytes), if_awaiting) {
                (Ok("answer"), None) => if_awaiting = Some(IfAwaiting::Answer),
                (Ok("withdraw"), None) => if_awaiting = Some(IfAwaiting::Withdraw),
                _ => {
                    return Err(invalid_body(
                        "ifAwaiting is sent once, as answer or withdraw.",
                    ));
                }
            },
            ("plan", None) => match std::str::from_utf8(&bytes).map(str::trim) {
                Ok("true") => plan = true,
                Ok("false") => {}
                _ => return Err(invalid_body("plan is true or false.")),
            },
            ("agentId", None) => match std::str::from_utf8(&bytes) {
                Ok(id) if !id.trim().is_empty() && agent_id.is_none() => {
                    agent_id = Some(id.trim().to_owned())
                }
                _ => return Err(invalid_body("agentId is sent once, as an agent ID.")),
            },
            ("implement", None) => match std::str::from_utf8(&bytes).map(str::trim) {
                Ok("true") => implement = true,
                Ok("false") => {}
                _ => return Err(invalid_body("implement is true or false.")),
            },
            ("stop", None) => match std::str::from_utf8(&bytes).map(str::trim) {
                Ok("true") => stop = true,
                Ok("false") => {}
                _ => return Err(invalid_body("stop is true or false.")),
            },
            ("images", Some(file_name)) => images.push(RequestImage {
                name: file_name,
                bytes: bytes.to_vec(),
            }),
            _ => {
                return Err(invalid_body(
                    "Parts are text, targetTaskId, plan, agentId, implement, ifAwaiting, stop, and images.",
                ));
            }
        }
    }
    if stop && (target.is_none() || plan) {
        return Err(invalid_body("stop needs a card and starts no plan."));
    }
    let Some(text) = text.or_else(|| stop.then(String::new)) else {
        return Err(invalid_body("text is required."));
    };
    if plan && target.is_some() {
        return Err(invalid_body("A request for a card starts no plan."));
    }
    if implement && !plan {
        return Err(invalid_body("implement needs plan."));
    }
    if agent_id.is_some() && !plan {
        return Err(invalid_body("agentId needs plan."));
    }
    Ok(RequestForm {
        text,
        target,
        images,
        plan,
        agent_id,
        implement,
        if_awaiting: if_awaiting.unwrap_or_default(),
        stop,
    })
}

/// Store the form as a request (a note when it has a target card), and answer `201`.
pub(crate) async fn store_request(
    headers: HeaderMap,
    state: Arc<AppState>,
    raw_project: String,
    form: RequestForm,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(project) => project,
        Err(error) => return rap_error_response(&error),
    };
    // Check the planning agent and its tool before saving the request.
    let agent = if form.plan {
        match request_plan::plan_agent(&state, &project, form.agent_id).await {
            Ok(agent) => Some(agent),
            Err(response) => return response,
        }
    } else {
        None
    };
    let implement = form.implement;
    let project_for_plan = project.clone();
    let result = with_request_files(&state, &headers, move |store| {
        store.send_request(
            &project,
            SendRequestInput {
                text: form.text,
                images: form.images,
                target: form.target,
            },
            crate::clock::now(),
        )
    })
    .await;
    match result {
        Ok(request) if let Some(agent) = agent => {
            refresh_index(&state);
            match request_plan::start_request_plan(
                &state,
                &project_for_plan,
                &request,
                &agent,
                implement,
            ) {
                Ok((_, accepted)) => json_response(
                    StatusCode::CREATED,
                    &serde_json::json!({ "request": accepted, "planStarted": true }),
                ),
                Err(response) => *response,
            }
        }
        Ok(request) => {
            refresh_index(&state);
            json_response(
                StatusCode::CREATED,
                &serde_json::json!({ "request": request }),
            )
        }
        Err(error) => rap_error_response(&error),
    }
}

pub(crate) fn invalid_body(reason: &str) -> Response {
    rap_error_response(&CliError::InvalidValue {
        field: "body".into(),
        reason: reason.into(),
    })
}

/// `POST …/messages/answers/multipart`: the same answers with images. The body has one
/// `metadata` part (the JSON of `POST …/messages/answers`) and image parts named
/// `images.<questionId>`, each stored under that question's `attachments/` folder.
pub(crate) async fn answer_questions_multipart(
    headers: HeaderMap,
    state: Arc<AppState>,
    raw_project: String,
    multipart: Result<axum::extract::Multipart, axum::extract::multipart::MultipartRejection>,
) -> Response {
    let invalid_body = |reason: &str| {
        rap_error_response(&CliError::InvalidValue {
            field: "body".into(),
            reason: reason.into(),
        })
    };
    let Ok(mut multipart) = multipart else {
        return invalid_body("The body must be multipart/form-data.");
    };
    let mut input: Option<AnswersInput> = None;
    let mut images: Vec<(String, RequestImage)> = Vec::new();
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(_) => return invalid_body("The multipart body could not be read."),
        };
        let name = field.name().unwrap_or_default().to_owned();
        let file_name = field.file_name().map(str::to_owned);
        let Ok(bytes) = field.bytes().await else {
            return invalid_body("A multipart part could not be read.");
        };
        match (name.as_str(), file_name) {
            ("metadata", None) if input.is_none() => match serde_json::from_slice(&bytes) {
                Ok(value) => input = Some(value),
                Err(_) => return invalid_body("metadata is not the JSON of the answers."),
            },
            (part, Some(file_name)) if part.starts_with("images.") => images.push((
                part["images.".len()..].to_owned(),
                RequestImage {
                    name: file_name,
                    bytes: bytes.to_vec(),
                },
            )),
            _ => return invalid_body("Parts are metadata once and images.<questionId>."),
        }
    }
    let Some(input) = input else {
        return invalid_body("metadata is required.");
    };
    if images
        .iter()
        .any(|(id, _)| !input.answers.iter().any(|a| &a.question_id == id))
    {
        return invalid_body("An image names a question that is not answered.");
    }
    // Each answer is built with the images of its question, so a repeated ID would copy the
    // uploaded bytes once per repeat. The store refuses it in the same words, but only later.
    if let Some(repeated) = repeated_answer(&input.answers) {
        return rap_error_response(&CliError::InvalidValue {
            field: "answers".into(),
            reason: format!("{repeated} is answered twice."),
        });
    }
    let items = input
        .answers
        .into_iter()
        .map(|a| {
            let mine = images
                .iter()
                .filter(|(id, _)| *id == a.question_id)
                .map(|(_, image)| image.clone())
                .collect();
            AnswerItem {
                question_id: a.question_id,
                choice_id: a.choice_id,
                text: a.text,
                images: mine,
            }
        })
        .collect();
    record_answers(headers, state, raw_project, items).await
}

/// The first question ID that more than one answer names.
fn repeated_answer(answers: &[super::messages::AnswerInputItem]) -> Option<&str> {
    let mut seen = std::collections::HashSet::new();
    answers
        .iter()
        .map(|a| a.question_id.as_str())
        .find(|id| !seen.insert(*id))
}
