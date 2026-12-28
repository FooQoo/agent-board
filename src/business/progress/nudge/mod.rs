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
    /// Results and history: what the requester can see of the work.
    Record,
    /// Acceptance conditions and the lane a task is in.
    Acceptance,
    /// How cards move between the lanes and which task comes next.
    Flow,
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
    pub epic_id: Option<String>,
}

impl Reminder {
    /// The key a session remembers the reminder by: the rule and what it is about.
    pub fn key(&self) -> String {
        format!("{}|{:?}|{:?}", self.rule, self.task_id, self.epic_id)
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
                epic_id: f.epic_id,
            })
            .collect()
    }
}

/// The `reminders` of the progress table: every rule, in registry order.
pub fn state_reminders(progress: &Progress, now: DateTime<Utc>) -> Vec<Reminder> {
    let facts = Facts {
        progress: Some(progress),
        now,
        lang: Lang::from_locale(progress.locale.as_deref()),
    };
    rules::RULES
        .iter()
        .flat_map(|rule| rule.run(&facts))
        .collect()
}
