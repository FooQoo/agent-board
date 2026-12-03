//! The kind of a question. A decision waits for an answer; a notice tells the person what the
//! agent decided and kept going with, so no task waits on it.

use serde::{Deserialize, Serialize};

use crate::file_store::model::Choice;
use crate::file_store::validate::{Defect, OTHER};
use crate::nudge::Lang;

/// The choice that closes a notice ("Got it"); it is always the first and the recommended one.
pub const NOTICE_OK: &str = "ok";
/// The choice that asks the card's agent to redo what it decided.
pub const NOTICE_REDO: &str = "redo";
/// The choice that stops the card's run.
pub const NOTICE_STOP: &str = "stop";
/// How long a notice nobody answered stays before the board closes it.
pub const NOTICE_LIFETIME_DAYS: i64 = 7;

/// Whether a question waits for an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuestionKind {
    /// The work waits for the answer.
    #[default]
    Decision,
    /// The work goes on; the person is told, and may close it, ask for a redo, or stop it.
    Notice,
}

impl QuestionKind {
    pub fn is_decision(&self) -> bool {
        *self == QuestionKind::Decision
    }

    pub fn as_str(self) -> &'static str {
        match self {
            QuestionKind::Decision => "decision",
            QuestionKind::Notice => "notice",
        }
    }
}

impl super::model::Question {
    /// Whether this is an open notice nobody answered for the whole lifetime of a notice.
    pub fn notice_expired(&self, now: chrono::DateTime<chrono::Utc>) -> bool {
        self.is_notice()
            && self.state() == super::model::MessageState::Open
            && now >= self.created_at + chrono::Duration::days(NOTICE_LIFETIME_DAYS)
    }
}

fn is_notice_choice(id: &str) -> bool {
    matches!(id, NOTICE_OK | NOTICE_REDO | NOTICE_STOP)
}

/// The choices of a notice as the board stores them: `ok` first (added with its default label
/// when the agent left it out), then the `redo` and `stop` the agent offered. Any other choice,
/// or a repeated one, is refused.
pub fn notice_choices(asked: Vec<Choice>, lang: Lang) -> Result<Vec<Choice>, Defect> {
    let mut out: Vec<Choice> = Vec::new();
    let mut taken = 0;
    for id in [NOTICE_OK, NOTICE_REDO, NOTICE_STOP] {
        match asked.iter().find(|c| c.id == id) {
            Some(choice) => {
                taken += 1;
                out.push(Choice {
                    id: choice.id.clone(),
                    label: choice.label.trim().to_string(),
                });
            }
            None if id == NOTICE_OK => out.push(Choice {
                id: id.to_string(),
                label: lang.pick("Got it", "了解").to_string(),
            }),
            None => {}
        }
    }
    if asked.len() != taken {
        return Err(Defect {
            field: "choices".into(),
            reason: "A notice offers only the choices ok, redo, and stop, each once.".into(),
        });
    }
    Ok(out)
}

/// The defects of the choices of a notice that was written to a file.
pub fn notice_defect(choices: &[Choice], recommended: Option<&str>) -> Option<Defect> {
    let defect = |field: &str, reason: &str| {
        Some(Defect {
            field: field.into(),
            reason: reason.into(),
        })
    };
    if choices.first().map(|c| c.id.as_str()) != Some(NOTICE_OK) {
        return defect("choices", "A notice has the choice ok first.");
    }
    // The board adds `other` last; a notice stored before it was added has none.
    let own = match choices.split_last() {
        Some((last, rest)) if last.id == OTHER => {
            if !(1..=200).contains(&last.label.trim().chars().count()) {
                return defect("choices", "A choice label is 1 to 200 characters.");
            }
            rest
        }
        _ => choices,
    };
    let mut seen = std::collections::HashSet::new();
    for choice in own {
        if !is_notice_choice(&choice.id) || !seen.insert(choice.id.as_str()) {
            return defect(
                "choices",
                "A notice offers only the choices ok, redo, and stop, each once.",
            );
        }
        let chars = choice.label.trim().chars().count();
        if !(1..=200).contains(&chars) {
            return defect("choices", "A choice label is 1 to 200 characters.");
        }
    }
    match recommended {
        Some(NOTICE_OK) | None => None,
        Some(_) => defect("recommended", "The recommended choice of a notice is ok."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(id: &str, label: &str) -> Choice {
        Choice {
            id: id.into(),
            label: label.into(),
        }
    }

    #[test]
    fn ok_is_added_first_and_other_choices_are_refused() {
        let made = notice_choices(vec![choice("stop", "Halt")], Lang::En).unwrap();
        let ids: Vec<&str> = made.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["ok", "stop"]);
        assert_eq!(made[0].label, "Got it");
        assert_eq!(made[1].label, "Halt");
        assert_eq!(notice_choices(Vec::new(), Lang::En).unwrap().len(), 1);
        assert!(notice_choices(vec![choice("maybe", "Maybe")], Lang::En).is_err());
        assert!(notice_choices(vec![choice("ok", "A"), choice("ok", "B")], Lang::En).is_err());
        assert!(notice_defect(&made, Some("ok")).is_none());
        let mut with_other = made.clone();
        with_other.push(choice("other", "Other"));
        assert!(notice_defect(&with_other, Some("ok")).is_none());
        with_other.swap(1, 2);
        assert!(notice_defect(&with_other, Some("ok")).is_some());
        assert!(notice_defect(&[choice("stop", "Stop")], None).is_some());
        let ja = notice_choices(vec![choice("stop", "Halt")], Lang::Ja).unwrap();
        assert_eq!((ja[0].id.as_str(), ja[0].label.as_str()), ("ok", "了解"));
        assert_eq!(ja[1].label, "Halt");
    }
}
