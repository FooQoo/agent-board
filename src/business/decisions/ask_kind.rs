//! What the kind of a question changes in how it is stored.

use crate::business::decisions::record::{NOTICE_OK, QuestionKind, notice_choices};
use crate::business::store::model::Choice;
use crate::business::store::validate;
use crate::error::CliError;
use crate::foundation::lang::Lang;

/// The choices and the recommended choice a question is stored with. A decision keeps what the
/// agent gave. A notice always has `ok` first and recommends it, so "Got it" ("了解" on a Japanese board) is the default.
pub(super) fn choices_for(
    kind: QuestionKind,
    asked: &[Choice],
    recommended: Option<String>,
    lang: Lang,
) -> Result<(Vec<Choice>, Option<String>), CliError> {
    match kind {
        QuestionKind::Decision if asked.is_empty() => Ok((Vec::new(), recommended)),
        QuestionKind::Decision => Ok((validate::normalize_choices(asked.to_vec())?, recommended)),
        QuestionKind::Notice => {
            let choices =
                notice_choices(asked.to_vec(), lang).map_err(|d| CliError::InvalidValue {
                    field: d.field,
                    reason: d.reason,
                })?;
            Ok((choices, recommended.or_else(|| Some(NOTICE_OK.to_string()))))
        }
    }
}
