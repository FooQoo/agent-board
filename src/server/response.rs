//! The JSON error body and the responses every router shares.

use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::error::CliError;

#[derive(Serialize)]
struct ErrorBody {
    error: ErrorDetail,
}

#[derive(Serialize)]
struct ErrorDetail {
    code: String,
    message: String,
    reason: String,
}

pub(crate) fn error_response(
    status: StatusCode,
    code: &str,
    message: impl Into<String>,
    reason: impl Into<String>,
) -> Response {
    let body = ErrorBody {
        error: ErrorDetail {
            code: code.to_string(),
            message: message.into(),
            reason: reason.into(),
        },
    };
    json_response(status, &body)
}

pub(crate) fn runtime_error_response(error: &CliError) -> Response {
    let status = match error {
        CliError::TaskNotFound { .. }
        | CliError::ResultPlanNotFound { .. }
        | CliError::ProjectNotFound { .. }
        | CliError::AttachmentNotFound { .. }
        | CliError::EpicNotFound { .. }
        | CliError::MessageNotFound { .. } => StatusCode::NOT_FOUND,
        CliError::HumanOnly { .. }
        | CliError::AiOnly { .. }
        | CliError::OrchestratorRefused { .. }
        | CliError::NotConnected
        | CliError::NotAssignee { .. } => StatusCode::FORBIDDEN,
        CliError::AgentInUse { .. }
        | CliError::AgentNameTaken { .. }
        | CliError::NoAgentForRole { .. } => StatusCode::CONFLICT,
        CliError::AgentNotFound { .. } => StatusCode::NOT_FOUND,
        CliError::NoteTargetClosed { .. } => StatusCode::BAD_REQUEST,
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
        | CliError::ProjectHasNoFolder { .. } => StatusCode::CONFLICT,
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
    };
    error_response(status, error.code(), error.message(), error.reason())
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
