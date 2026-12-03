//! Checks and normalization of a decision request's choices.

use std::collections::HashSet;

use super::{Defect, defect};
use crate::domain::{MAX_CHOICE_ID_CHARS, MAX_CHOICE_LABEL_CHARS, MAX_CHOICES, MIN_CHOICES};
use crate::error::CliError;
use crate::file_store::model::Choice;
use crate::nudge::Lang;

/// The choice the board adds last to every question: the person picks it when no other choice
/// fits and writes the answer in the note. Agents cannot offer it themselves.
pub const OTHER: &str = "other";

/// The `other` choice, labeled in the board's language.
pub fn other_choice(lang: Lang) -> Choice {
    Choice {
        id: OTHER.to_owned(),
        label: lang
            .pick("Other (write in the note)", "その他(メモに記載)")
            .to_owned(),
    }
}

/// The first defect of a stored question's choices, if any. Field names are relative:
/// `choices`, `choices.id`, or `choices.label`.
pub fn choice_defect(choices: &[Choice]) -> Option<Defect> {
    if !(MIN_CHOICES..=MAX_CHOICES).contains(&choices.len()) {
        return Some(defect("choices", "A question must have 2 to 10 choices."));
    }
    choice_items_defect(choices).or_else(|| other_place_defect(choices))
}

/// `other` may appear only as the last choice.
pub fn other_place_defect(choices: &[Choice]) -> Option<Defect> {
    let last = choices.len().saturating_sub(1);
    choices
        .iter()
        .position(|c| c.id == OTHER)
        .filter(|at| *at != last)
        .map(|_| defect("choices.id", "The choice other is always the last one."))
}

/// Validate choice contents independently of request cardinality, including a
/// single selection retained in a resolved answer.
pub(super) fn choice_items_defect(choices: &[Choice]) -> Option<Defect> {
    let mut ids = HashSet::new();
    for choice in choices {
        let id_ok = (1..=MAX_CHOICE_ID_CHARS).contains(&choice.id.len())
            && choice
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !id_ok {
            return Some(defect(
                "choices.id",
                "Choice IDs are 1 to 64 ASCII letters, digits, hyphens, or underscores.",
            ));
        }
        if !ids.insert(choice.id.as_str()) {
            return Some(defect(
                "choices.id",
                "Choice IDs must be unique within a request.",
            ));
        }
        let label_chars = choice.label.trim().chars().count();
        if !(1..=MAX_CHOICE_LABEL_CHARS).contains(&label_chars) {
            return Some(defect(
                "choices.label",
                "Choice labels must be 1 to 200 characters.",
            ));
        }
    }
    None
}

/// The first defect of the choices an agent offers: 2 to 9 of them, none of them `other`,
/// which the board adds itself.
pub fn asked_choice_defect(choices: &[Choice]) -> Option<Defect> {
    if !(MIN_CHOICES..MAX_CHOICES).contains(&choices.len()) {
        return Some(defect(
            "choices",
            "A question needs 2 to 9 choices; the board adds \"other\" as the last one.",
        ));
    }
    if choices.iter().any(|c| c.id == OTHER) {
        return Some(reserved_other());
    }
    choice_items_defect(choices)
}

/// The defect of a choice named `other` that an agent offered.
pub fn reserved_other() -> Defect {
    defect(
        "choices.id",
        "The choice id other is reserved: the board adds it as the last choice of every question.",
    )
}

/// Trim the labels of the choices an agent offers, check them, and add `other` last. A
/// violation is `InvalidValue`.
pub fn normalize_choices(choices: Vec<Choice>, lang: Lang) -> Result<Vec<Choice>, CliError> {
    let mut normalized: Vec<Choice> = choices
        .into_iter()
        .map(|c| Choice {
            id: c.id,
            label: c.label.trim().to_string(),
        })
        .collect();
    match asked_choice_defect(&normalized) {
        None => {
            normalized.push(other_choice(lang));
            Ok(normalized)
        }
        Some(d) => Err(CliError::InvalidValue {
            field: d.field,
            reason: d.reason,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choices(ids: &[&str]) -> Vec<Choice> {
        ids.iter()
            .map(|id| Choice {
                id: (*id).to_owned(),
                label: format!(" {id} "),
            })
            .collect()
    }

    #[test]
    fn the_board_adds_other_last_in_its_language() {
        let en = normalize_choices(choices(&["a", "b"]), Lang::En).unwrap();
        let ids: Vec<&str> = en.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "other"]);
        assert_eq!(en[0].label, "a");
        assert_eq!(en[2].label, "Other (write in the note)");
        let ja = normalize_choices(choices(&["a", "b"]), Lang::Ja).unwrap();
        assert_eq!(ja[2].label, "その他(メモに記載)");
        assert!(choice_defect(&ja).is_none());
    }

    #[test]
    fn an_agent_offers_two_to_nine_choices_and_never_other() {
        let nine = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];
        assert_eq!(
            normalize_choices(choices(&nine), Lang::En).unwrap().len(),
            10
        );
        for bad in [
            &[][..],
            &["a"][..],
            &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"][..],
        ] {
            let error = normalize_choices(choices(bad), Lang::En).unwrap_err();
            assert!(
                matches!(&error, CliError::InvalidValue { field, .. } if field == "choices"),
                "{error:?}"
            );
        }
        let error = normalize_choices(choices(&["a", "other"]), Lang::En).unwrap_err();
        assert!(
            matches!(&error, CliError::InvalidValue { reason, .. } if reason.contains("reserved")),
            "{error:?}"
        );
    }

    #[test]
    fn a_stored_question_has_choices_with_other_only_last() {
        assert!(choice_defect(&[]).is_some());
        assert!(choice_defect(&choices(&["a", "b"])).is_none());
        assert!(choice_defect(&choices(&["a", "b", "other"])).is_none());
        assert!(choice_defect(&choices(&["other", "a", "b"])).is_some());
    }
}
