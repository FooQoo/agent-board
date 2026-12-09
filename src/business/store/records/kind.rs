//! The kinds of record: where each one's file used to be, and the table that holds it.

use rusqlite::types::Value;

use crate::business::store::validate::EpicId;

/// The kinds of record, each a table keyed by the project and the record's ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The state of one task, formerly `tasks/<id>/task.json`.
    Task,
    /// The fields of one epic, formerly `epics/<id>/epic.json`.
    Epic,
    /// One message, formerly `qa/Q-<n>/QA.md`, as the same Markdown text.
    Message,
    /// One document of the whole project: `agents` (formerly `agents.json`), `connections`
    /// (formerly `.internal/connections.json`), or `set_aside` (formerly
    /// `notify/messages-set-aside.json`).
    Document,
}

/// Every kind, in the order a project's records are listed.
pub(crate) const KINDS: [Kind; 4] = [Kind::Task, Kind::Epic, Kind::Message, Kind::Document];

/// The project documents and the paths their files had in the project folder.
pub(super) const DOCUMENTS: [(&str, &str); 3] = [
    ("agents", "agents.json"),
    ("connections", ".internal/connections.json"),
    ("set_aside", "notify/messages-set-aside.json"),
];

impl Kind {
    pub(super) fn folder(self) -> &'static str {
        match self {
            Kind::Task => "tasks",
            Kind::Epic => "epics",
            Kind::Message => "qa",
            Kind::Document => "",
        }
    }

    pub(super) fn file(self) -> &'static str {
        match self {
            Kind::Task => "task.json",
            Kind::Epic => "epic.json",
            Kind::Message => "QA.md",
            Kind::Document => "",
        }
    }

    pub(super) fn table(self) -> &'static str {
        match self {
            Kind::Task => "board_tasks",
            Kind::Epic => "board_epics",
            Kind::Message => "board_messages",
            Kind::Document => "board_project_docs",
        }
    }

    /// The key a folder name stands for, or `None` when the name is not one of this kind.
    pub(super) fn key(self, name: &str) -> Option<Value> {
        match self {
            Kind::Task => task_number(name).map(Value::Integer),
            Kind::Epic => name
                .parse::<EpicId>()
                .ok()
                .map(|id| Value::Text(id.to_string())),
            Kind::Message => message_number(name).map(|_| Value::Text(name.to_string())),
            Kind::Document => DOCUMENTS
                .iter()
                .any(|(id, _)| *id == name)
                .then(|| Value::Text(name.to_string())),
        }
    }
}

fn task_number(text: &str) -> Option<i64> {
    if text.starts_with('0') || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<i64>().ok().filter(|n| *n > 0)
}

/// The number of a message ID `Q-<n>`, with no leading zero.
pub(super) fn message_number(name: &str) -> Option<i64> {
    task_number(name.strip_prefix("Q-")?)
}
