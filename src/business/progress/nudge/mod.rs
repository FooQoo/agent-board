//! Nudges: reminders of what an agent tends to forget. One registry, [`RULES`],
//! feeds the progress table (`reminders`, while the agent works).
//!
//! A rule is one entry of the registry and reads the progress table alone. Add a rule by adding
//! an entry to [`rules::RULES`] and its cases to `cases.rs`; see "Add a rule" in
//! `docs/dev/concepts/agents.md`.

mod rules;
mod state_rules;

#[cfg(test)]
mod cases;
#[cfg(test)]
mod cases_lane;
#[cfg(test)]
mod cases_state;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::business::progress::Progress;

pub use crate::foundation::lang::Lang;
pub use rules::RULES;

/// The part of the product a rule is about. A new area is one new variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    /// Questions to the user and their answers.
    Question,
    /// Results and history: what the requester can see of the work.
    Record,
    /// Acceptance conditions and the lane a task is in.
    Acceptance,
    /// A task's run state and which task comes next.
    RunState,
    /// Epics and their documents.
    Epic,
}

/// How sure a rule is about what it reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A fact the rule verified that is a violation.
    Definite,
    /// A trigger fired; the agent decides whether it applies.
    Check,
}

/// What a rule found, before the registry adds the rule's id and kind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Finding {
    pub text: String,
    pub task_id: Option<i64>,
    pub message_id: Option<String>,
    pub epic_id: Option<String>,
}

impl Finding {
    pub fn new(text: impl Into<String>) -> Finding {
        Finding {
            text: text.into(),
            ..Finding::default()
        }
    }
    pub fn task(mut self, id: i64) -> Finding {
        self.task_id = Some(id);
        self
    }
    pub fn message(mut self, id: impl Into<String>) -> Finding {
        self.message_id = Some(id.into());
        self
    }
    pub fn epic(mut self, id: impl Into<String>) -> Finding {
        self.epic_id = Some(id.into());
        self
    }
}

/// One reminder: an item of `reminders` in the progress table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    /// The id of the rule that gave it.
    pub rule: &'static str,
    pub kind: Kind,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub epic_id: Option<String>,
}

impl Reminder {
    /// The key a session remembers the reminder by: the rule and what it is about.
    pub fn key(&self) -> String {
        format!(
            "{}|{:?}|{:?}|{:?}",
            self.rule, self.task_id, self.message_id, self.epic_id
        )
    }
}

/// What a rule can look at.
#[derive(Clone, Copy)]
pub struct Facts<'a> {
    /// The bound project's progress table. `None` when it cannot be read.
    pub progress: Option<&'a Progress>,
    pub now: DateTime<Utc>,
    /// The language of the sentences the rules write: the project's locale.
    pub lang: Lang,
    /// This process belongs to a session the board launched for one card (it holds the
    /// connection secret). The board already started that card, and the session works on it
    /// alone, so the rules that tell a session to start or pick up a card stay silent.
    pub board_session: bool,
}

/// Whether this process belongs to a session the board launched for a card.
pub fn in_board_session() -> bool {
    crate::business::store::session_secret::load_secret().is_some()
}

/// One rule. Adding a rule is adding one entry to [`RULES`].
pub struct Rule {
    /// Stable kebab-case name, also the `rule` of its reminders and its row in
    /// the documentation.
    pub id: &'static str,
    pub area: Area,
    pub kind: Kind,
    /// The findings that apply; none when the rule does not trigger.
    pub check: fn(&Facts) -> Vec<Finding>,
}

impl Rule {
    /// The rule's reminders for `facts`.
    pub fn run(&self, facts: &Facts) -> Vec<Reminder> {
        (self.check)(facts)
            .into_iter()
            .map(|f| Reminder {
                rule: self.id,
                kind: self.kind,
                text: f.text,
                task_id: f.task_id,
                message_id: f.message_id,
                epic_id: f.epic_id,
            })
            .collect()
    }
}

/// The `reminders` of the progress table: every rule, in registry order.
pub fn state_reminders(
    progress: &Progress,
    now: DateTime<Utc>,
    board_session: bool,
) -> Vec<Reminder> {
    let facts = Facts {
        progress: Some(progress),
        now,
        lang: Lang::from_locale(progress.locale.as_deref()),
        board_session,
    };
    rules::RULES
        .iter()
        .flat_map(|rule| rule.run(&facts))
        .collect()
}
