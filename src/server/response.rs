//! The JSON failure body and the responses every router shares. Every failure the server
//! answers is `{"error":{"code","message","reason"}}`, built by [`crate::error::error_body`],
//! the same builder `agboard --json` prints with. A few answers add fields of their own next to
//! `error` (see [`cli_error_with`]).

use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::Value;

use crate::error::{CliError, error_body};

pub(crate) fn error_response(
    status: StatusCode,
    code: &str,
    message: impl Into<String>,
    reason: impl Into<String>,
) -> Response {
    json_response(status, &error_body(code, &message.into(), &reason.into()))
}

/// The HTTP status of an error.
pub(crate) fn status_of(error: &CliError) -> StatusCode {
    match error {
        CliError::TaskNotFound { .. }
        | CliError::ResultPlanNotFound { .. }
        | CliError::ProjectNotFound { .. }
        | CliError::AttachmentNotFound { .. }
        | CliError::EpicNotFound { .. }
        | CliError::MessageNotFound { .. }
        | CliError::RecordNotFound { .. } => StatusCode::NOT_FOUND,
        CliError::HumanOnly { .. }
        | CliError::AiOnly { .. }
        | CliError::OrchestratorRefused { .. }
        | CliError::ReturnRefused { .. }
        | CliError::NotConnected
        | CliError::NotAssignee { .. } => StatusCode::FORBIDDEN,
        CliError::AgentInUse { .. }
        | CliError::AgentNameTaken { .. }
        | CliError::NoAgentForRole { .. } => StatusCode::CONFLICT,
        CliError::AgentNotFound { .. } => StatusCode::NOT_FOUND,
        CliError::NoteTargetClosed { .. } | CliError::RequestInvalid { .. } => {
            StatusCode::BAD_REQUEST
        }
        CliError::QuestionsUnanswered { .. }
        | CliError::QuestionAnswered { .. }
        | CliError::QuestionWithdrawn { .. }
        | CliError::StartBlockedByQuestions { .. }
        | CliError::MessageClosed { .. }
        | CliError::MessageStillOpen { .. }
        | CliError::RequestAccepted { .. }
        | CliError::AnswerAccepted { .. }
        | CliError::QuestionOpen { .. }
        | CliError::RequestWithdrawn { .. }
        | CliError::TaskStatusChanged { .. }
        | CliError::CardRunning { .. }
        | CliError::EpicCardRunning { .. }
        | CliError::PlannedVersionChanged { .. }
        | CliError::ResultPlanDelivered { .. }
        | CliError::FinalResultHeld { .. }
        | CliError::TaskIsDraft { .. }
        | CliError::TaskInBacklog { .. }
        | CliError::EpicIsDraft { .. }
        | CliError::SendWithOpenQuestions { .. }
        | CliError::TaskIsDone { .. }
        | CliError::AcceptanceRequired { .. }
        | CliError::TaskNotDraft { .. }
        | CliError::InvalidStateForDraft { .. }
        | CliError::ProjectNameExists { .. }
        | CliError::EpicIdTaken { .. }
        | CliError::EpicInUse { .. }
        | CliError::EpicOpenEnded { .. }
        | CliError::ProjectHasNoFolder { .. }
        | CliError::Refused { .. } => StatusCode::CONFLICT,
        CliError::TaskArchived { .. }
        | CliError::TaskNotArchived { .. }
        | CliError::ArchiveTargetsChanged
        | CliError::TaskDocumentChanged { .. } => StatusCode::CONFLICT,
        CliError::InvalidArgument { .. }
        | CliError::InvalidValue { .. }
        | CliError::NoReleaseVersion
        | CliError::FileInvalid { .. }
        | CliError::InvalidStateForColumn { .. }
        | CliError::InvalidStateForAssignee
        | CliError::InvalidStateChange { .. }
        | CliError::ChoiceUnknown { .. }
        | CliError::ContentLanguageMismatch { .. }
        | CliError::MessageTypeMismatch { .. }
        | CliError::AttachmentLimitExceeded => StatusCode::UNPROCESSABLE_ENTITY,
        CliError::DatabaseBusy => StatusCode::SERVICE_UNAVAILABLE,
        CliError::DocsPathInvalid { .. } => StatusCode::BAD_REQUEST,
        CliError::DocsNotFound { .. } => StatusCode::NOT_FOUND,
        CliError::ReleaseDocRefused { .. } => StatusCode::CONFLICT,
        CliError::DocsNotMarkdown { .. } | CliError::DocsAssetType { .. } => {
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        }
        CliError::DocsTooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,
        CliError::DocsNotUtf8 { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        CliError::DocsNotImplemented => StatusCode::NOT_IMPLEMENTED,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// The error's body with its status.
pub(crate) fn runtime_error_response(error: &CliError) -> Response {
    json_response(status_of(error), &error.body())
}

/// The error's body with fields of the answer's own next to `error`, such as the status a
/// task has now. `extra` is a JSON object; its `error` field, if any, is ignored.
pub(crate) fn cli_error_with(error: &CliError, extra: Value) -> Response {
    json_response(status_of(error), &with_extra(error.body(), extra))
}

/// `body` with the fields of the object `extra` added; `error` is never replaced.
fn with_extra(mut body: Value, extra: Value) -> Value {
    if let (Value::Object(fields), Value::Object(more)) = (&mut body, extra) {
        for (key, value) in more {
            fields.entry(key).or_insert(value);
        }
    }
    body
}

/// A 409 refusal whose reason says why, such as a run start the board refuses.
pub(crate) fn refused(reason: impl Into<String>) -> Response {
    runtime_error_response(&CliError::Refused {
        reason: reason.into(),
    })
}

/// A 409 refusal under a code of its own, so a caller can tell it from other refusals.
pub(crate) fn refused_as(code: &str, reason: impl Into<String>, extra: Value) -> Response {
    let error = CliError::Refused {
        reason: reason.into(),
    };
    let body = error_body(code, &error.message(), &error.reason());
    json_response(StatusCode::CONFLICT, &with_extra(body, extra))
}

/// A 500 for a failure inside the server, such as a blocking task that did not finish.
pub(crate) fn server_failed(error: impl std::fmt::Display) -> Response {
    runtime_error_response(&CliError::ServerFailed {
        reason: error.to_string(),
    })
}

/// A failure of the run store, converted by the one `From<RuntimeError> for CliError`.
pub(crate) fn runtime_error(error: crate::system::store::RuntimeError) -> Response {
    runtime_error_response(&CliError::from(error))
}

/// A `sections` query that is not `document`, `history` or `document,history`.
pub(crate) fn invalid_sections() -> Response {
    error_response(
        StatusCode::BAD_REQUEST,
        super::contracts::INVALID_SECTIONS,
        "sections is invalid.",
        "sections must be document, history or document,history.",
    )
}

pub(crate) fn forbidden(reason: &str) -> Response {
    error_response(
        StatusCode::FORBIDDEN,
        "forbidden",
        "request is not allowed.",
        reason,
    )
}

pub(crate) fn json_response<T: Serialize>(status: StatusCode, body: &T) -> Response {
    match serde_json::to_vec(body) {
        Ok(bytes) => (
            status,
            [
                (header::CONTENT_TYPE, "application/json"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The page holds a token from an earlier server (the server was restarted). Its writes are refused with a
/// code of their own, so the page can ask the person to reload instead of retrying.
pub(crate) fn page_out_of_date() -> Response {
    error_response(
        StatusCode::FORBIDDEN,
        "page_out_of_date",
        "The server was restarted, so this page is out of date.",
        "Reload the page to load the current token. Changes made on this page are not saved.",
    )
}

/// A stored file's bytes with the headers that stop a browser from sniffing them.
pub(crate) fn file_response(content_type: &str, bytes: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type.to_string()),
            (header::CACHE_CONTROL, "no-store".to_string()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        ],
        bytes,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::store::RuntimeError;

    #[test]
    fn a_run_store_failure_keeps_its_status() {
        let status = |error: RuntimeError| status_of(&CliError::from(error));
        assert_eq!(
            status(RuntimeError::NotFound("work")),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            status(RuntimeError::InvalidInput("bad")),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(status(RuntimeError::Conflict("run")), StatusCode::CONFLICT);
        assert_eq!(
            status(RuntimeError::ForeignDatabase),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[test]
    fn extra_fields_sit_next_to_the_error_and_never_replace_it() {
        let body = with_extra(
            CliError::Refused { reason: "r".into() }.body(),
            serde_json::json!({ "blockedBy": 3, "error": "x" }),
        );
        assert_eq!(body["blockedBy"], 3);
        assert_eq!(body["error"]["code"], "conflict");
        assert_eq!(body["error"]["reason"], "r");
    }
}
