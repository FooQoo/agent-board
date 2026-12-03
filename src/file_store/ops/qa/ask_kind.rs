//! What the kind of a question changes in how it is stored.

use crate::file_store::model::Choice;
use crate::file_store::qa::{NOTICE_OK, QuestionKind, notice_choices};
use crate::file_store::validate::{
    self, Defect, OTHER, asked_choice_defect, other_choice, reserved_other,
};
use crate::nudge::Lang;

/// The choices and the recommended choice a question is stored with. A decision keeps the 2 to 9
/// choices the agent gave, with their labels trimmed. A notice always has `ok` first and
/// recommends it, so "Got it" ("了解" on a Japanese board) is the default. Both end with
/// `other`, which the board adds; an agent cannot offer or recommend it.
pub(super) fn choices_for(
    kind: QuestionKind,
    asked: &[Choice],
    recommended: Option<String>,
    lang: Lang,
) -> Result<(Vec<Choice>, Option<String>), Defect> {
    if recommended.as_deref() == Some(OTHER) {
        return Err(Defect {
            field: "recommendedChoiceId".into(),
            reason: "The choice other cannot be recommended.".into(),
        });
    }
    let (mut choices, recommended) = match kind {
        QuestionKind::Decision => {
            let trimmed: Vec<Choice> = asked
                .iter()
                .map(|c| Choice {
                    id: c.id.clone(),
                    label: c.label.trim().to_string(),
                })
                .collect();
            if let Some(d) = asked_choice_defect(&trimmed) {
                return Err(d);
            }
            (trimmed, recommended)
        }
        QuestionKind::Notice => {
            if asked.iter().any(|c| c.id == OTHER) {
                return Err(reserved_other());
            }
            (
                notice_choices(asked.to_vec(), lang)?,
                recommended.or_else(|| Some(NOTICE_OK.to_string())),
            )
        }
    };
    choices.push(other_choice(lang));
    debug_assert!(validate::other_place_defect(&choices).is_none());
    Ok((choices, recommended))
}
