use crate::error::CliError;

pub const MAX_ATTACHMENT_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_TASK_ATTACHMENTS: usize = 20;
pub const MAX_TASK_ATTACHMENT_BYTES: usize = 50 * 1024 * 1024;

/// Decision requests require 2 to 10 choices, each with a label of at most
/// `MAX_CHOICE_LABEL_CHARS` and an ID of at most `MAX_CHOICE_ID_CHARS`.
pub const MIN_CHOICES: usize = 2;
pub const MAX_CHOICES: usize = 10;
pub const MAX_CHOICE_ID_CHARS: usize = 64;
pub const MAX_CHOICE_LABEL_CHARS: usize = 200;
/// A question, and a free-text answer, of at most this many characters.
pub const MAX_QUESTION_CHARS: usize = 5_000;
pub const MAX_ANSWER_TEXT_CHARS: usize = 2_000;

pub fn validate_attachment(id: &str, name: &str, bytes: &[u8]) -> Result<&'static str, CliError> {
    if id.len() != 32
        || !id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(CliError::InvalidValue {
            field: "attachmentId".into(),
            reason: "Attachment IDs must be 32 lowercase hexadecimal characters.".into(),
        });
    }
    if name.is_empty() || name.rsplit(['/', '\\']).next().unwrap_or(name).is_empty() {
        return Err(CliError::InvalidValue {
            field: "name".into(),
            reason: "Attachment names must not be empty.".into(),
        });
    }
    if bytes.is_empty() || bytes.len() > MAX_ATTACHMENT_BYTES {
        return Err(CliError::InvalidValue {
            field: "attachment".into(),
            reason: "Images must be at most 10 MiB.".into(),
        });
    }
    let format = image::guess_format(bytes).map_err(|_| CliError::InvalidValue {
        field: "attachment".into(),
        reason: "Only PNG, JPEG, WebP, and GIF images are accepted.".into(),
    })?;
    let media_type = match format {
        image::ImageFormat::Png => "image/png",
        image::ImageFormat::Jpeg => "image/jpeg",
        image::ImageFormat::WebP => "image/webp",
        image::ImageFormat::Gif => "image/gif",
        _ => {
            return Err(CliError::InvalidValue {
                field: "attachment".into(),
                reason: "Only PNG, JPEG, WebP, and GIF images are accepted.".into(),
            });
        }
    };
    image::load_from_memory_with_format(bytes, format).map_err(|_| CliError::InvalidValue {
        field: "attachment".into(),
        reason: "The image is invalid.".into(),
    })?;
    Ok(media_type)
}

const NAME_MAX: usize = 50;
pub const MAX_TITLE_CHARS: usize = 100;
const REASON_MAX: usize = 100;
const DESCRIPTION_MAX: usize = 50_000;

fn invalid(field: &str, reason: impl Into<String>) -> CliError {
    CliError::InvalidValue {
        field: field.to_string(),
        reason: reason.into(),
    }
}

/// Trim, then require 1..=`max` Unicode scalar values on a single line.
fn one_line(value: &str, max: usize) -> Option<String> {
    let trimmed = value.trim();
    let count = trimmed.chars().count();
    if count == 0 || count > max || trimmed.contains(['\n', '\r']) {
        return None;
    }
    Some(trimmed.to_string())
}

pub fn validate_board_name(value: &str) -> Result<String, CliError> {
    one_line(value, NAME_MAX).ok_or_else(|| {
        invalid(
            "name",
            "Board names must be 1 to 50 characters on one line.",
        )
    })
}

/// Project names follow the same rule as board names: trimmed, 1 to 50 Unicode
/// scalar values, one line.
pub fn validate_project_name(value: &str) -> Result<String, CliError> {
    one_line(value, NAME_MAX).ok_or_else(|| {
        invalid(
            "name",
            "Project names must be 1 to 50 characters on one line.",
        )
    })
}

pub fn validate_title(value: &str) -> Result<String, CliError> {
    one_line(value, MAX_TITLE_CHARS)
        .ok_or_else(|| invalid("title", "Titles must be 1 to 100 characters on one line."))
}

/// Convert CRLF to LF, then require at most 50,000 Unicode scalar values.
/// Surrounding whitespace is kept.
pub fn normalize_and_validate_description(value: &str) -> Result<String, CliError> {
    let normalized = value.replace("\r\n", "\n");
    let count = normalized.chars().count();
    if count > DESCRIPTION_MAX {
        return Err(invalid(
            "description",
            format!("Descriptions must be 50,000 characters or fewer. This one has {count}."),
        ));
    }
    Ok(normalized)
}

pub fn validate_reason(value: &str) -> Result<String, CliError> {
    one_line(value, REASON_MAX)
        .ok_or_else(|| invalid("reason", "Reasons must be 1 to 100 characters on one line."))
}

const WORK_REASON_MAX: usize = 10_000;

/// Normalize line endings, trim the outer boundary, and validate a work-history reason.
pub fn validate_work_reason(value: &str) -> Result<String, CliError> {
    let normalized = value.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = normalized.trim();
    let count = value.chars().count();
    if trimmed.is_empty() || count > WORK_REASON_MAX {
        return Err(invalid("reason", "Reasons must be 1 to 10000 characters."));
    }
    Ok(trimmed.to_owned())
}
