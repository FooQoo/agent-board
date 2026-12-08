//! Where a request sent to a card goes. A card that waits for an answer takes the request as
//! the answer to its open question with the lowest number, or, when the person says it is a
//! different request, withdraws that question and keeps the request as a note. Any other card
//! keeps it as a note in its inbox, and a card that is stopped resumes its saved session to
//! take it (`note_resume`). A request with no card is stored as it is.

use std::sync::Arc;

use axum::extract::Multipart;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use super::live as note_live;
use super::plan as note_plan;
use crate::business::decisions::record::AnswerVia;
use crate::business::decisions::{AnswerItem, SendRequestInput};
use crate::server::AppState;
use crate::server::api::run_stop::stop_card_run;
use crate::server::messages_send::{IfAwaiting, RequestForm, read_request_form, store_request};
use crate::server::response::{json_response, refused, refused_as, runtime_error_response};
use crate::server::runs::note_resume::{self, NoteRoute};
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
    // The command saves other requests itself; with its secret it may only start planning.
    if crate::server::api::cli_scope::by_cli() && (!form.plan || form.target.is_some() || form.stop)
    {
        return crate::server::response::forbidden(crate::server::api::cli_scope::REFUSAL);
    }
    let (Some(task_id), Ok(project)) = (form.target, parse_project_id(&raw_project)) else {
        return store_request(headers, state, raw_project, form).await;
    };
    if form.stop {
        return stop_then_note(headers, state, project, task_id, form).await;
    }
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
            IfAwaiting::Withdraw => note(headers, state, project, Some(question.id), form).await,
        },
        Ok(None) => note(headers, state, project, None, form).await,
        Err(error) => runtime_error_response(&error),
    }
}

/// Stop the card's run, and keep the text, if any, as a note that is not delivered now: the
/// stopped session takes it, with any other pending note, when a later note resumes it. A card
/// with no active run is not changed by the stop.
async fn stop_then_note(
    headers: HeaderMap,
    state: Arc<AppState>,
    project: crate::domain::ProjectId,
    task_id: i64,
    form: RequestForm,
) -> Response {
    let stopped = match stop_card_run(&state, &headers, &project, task_id).await {
        Ok(result) => result,
        Err(response) => return *response,
    };
    let mut body = serde_json::json!({
        "stopped": stopped.stopped,
        "task": stopped.task,
        "run": stopped.run,
    });
    if form.text.trim().is_empty() && form.images.is_empty() {
        return json_response(StatusCode::OK, &body);
    }
    let stored = with_request_files(&state, &headers, move |store| {
        store.send_request(
            &project,
            SendRequestInput {
                text: form.text,
                images: form.images,
                target: form.target,
                agent_id: None,
            },
            crate::clock::now(),
        )
    })
    .await;
    match stored {
        Ok(request) => {
            refresh_index(&state);
            body["request"] = serde_json::json!(request);
            json_response(StatusCode::CREATED, &body)
        }
        Err(error) => runtime_error_response(&error),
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
        Err(error) => runtime_error_response(&error),
    }
}

/// Keep the request as a note of its card, withdrawing `withdrawn` (the question the card
/// waited on) when the person sent a different request. A note for a card with a live run is
/// typed into that run; one for a card that is stopped is delivered at once by resuming its
/// saved session, when the card has one.
async fn note(
    headers: HeaderMap,
    state: Arc<AppState>,
    project: crate::domain::ProjectId,
    withdrawn: Option<String>,
    form: RequestForm,
) -> Response {
    let task_id = form.target.expect("a note has a card");
    let shared = state.clone();
    let result = with_request_files(&state, &headers, move |store| {
        // An unknown card is `task_not_found`, not a refusal to resume.
        crate::system::runs::state::view::task(&store, &project, task_id)?;
        // A card whose run takes live messages gets the note typed into it; any other card that
        // is stopped resumes its saved session. A resume that cannot happen is refused before
        // anything is written, so the person can fix the cause and send again.
        let live = note_live::live_work(&shared, &project, task_id);
        let route = match live {
            Some(_) => NoteRoute::Elsewhere,
            None => match note_resume::plan(&shared, &store, &project, task_id) {
                Ok(route) => route,
                Err(reason) => return Ok(Err(reason)),
            },
        };
        // The request is stored first: a card that is Done refuses it, and then the question
        // is left as it was.
        let request = store.send_request(
            &project,
            SendRequestInput {
                text: form.text,
                images: form.images,
                target: form.target,
                agent_id: None,
            },
            crate::clock::now(),
        )?;
        if let Some(id) = &withdrawn {
            store.withdraw_question_for_note(&project, id, crate::clock::now())?;
        }
        let lang = crate::foundation::lang::saved_lang(&shared.shared);
        let delivery = match (live, route) {
            (Some(work), _) => Some(
                note_live::deliver(&shared, &store, &project, task_id, work)
                    .map(|()| ("liveWorkId", work)),
            ),
            (None, NoteRoute::Run(plan)) => Some(
                note_resume::deliver(&shared, &store, &project, task_id, plan).map(|run| {
                    let key = if run.resumed {
                        "resumedWorkId"
                    } else {
                        "startedWorkId"
                    };
                    (key, run.work.0)
                }),
            ),
            // A card that has not run is revised by the planning agent.
            (None, NoteRoute::Plan) => Some(
                match note_plan::deliver(&shared, &store, &project, task_id, &request.id) {
                    Ok(Some(work)) => Ok(("plannedWorkId", work.0)),
                    // A planning run started for another note meanwhile took this one too.
                    Ok(None) => {
                        return Ok(Ok((
                            store.request(&project, &request.id).unwrap_or(request),
                            withdrawn,
                            None,
                        )));
                    }
                    Err(held) => {
                        note_resume::record_held(&store, &project, task_id, &held);
                        Err(held.in_lang(lang).to_owned())
                    }
                },
            ),
            // The note waits for the card's next run: the person and the card's history are
            // told why the board did not start it.
            (None, NoteRoute::Held(held)) => {
                note_resume::record_held(&store, &project, task_id, &held);
                Some(Err(held.in_lang(lang).to_owned()))
            }
            (None, NoteRoute::Elsewhere) => None,
        };
        let request = store.request(&project, &request.id).unwrap_or(request);
        Ok(Ok((request, withdrawn, delivery)))
    })
    .await;
    match result {
        Ok(Ok((request, withdrawn, delivery))) => {
            refresh_index(&state);
            let mut body = serde_json::json!({ "request": request });
            if let Some(id) = withdrawn {
                body["withdrawnQuestionId"] = id.into();
            }
            match delivery {
                Some(Ok((key, work))) => body[key] = work.into(),
                Some(Err(reason)) => body["deliveryRefused"] = reason.into(),
                None => {}
            }
            json_response(StatusCode::CREATED, &body)
        }
        Ok(Err(refusal)) => match refusal.code {
            Some(code) => refused_as(code, refusal.reason, serde_json::json!({})),
            None => refused(refusal.reason),
        },
        Err(error) => runtime_error_response(&error),
    }
}
