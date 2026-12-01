//! Persisted shapes of the shared files (MODEL.md, "共有領域の形式") and the
//! task view that the readers return.
//!
//! The file shapes are strict: unknown fields are rejected and every JSON file
//! carries `formatVersion`. The view is what callers receive for a task.

mod attachment;
mod epic;
mod held_final;
mod task;
mod task_view;

pub use self::attachment::*;
pub use self::epic::*;
pub use self::held_final::*;
pub use self::task::*;
pub use self::task_view::*;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::{Actor, ProjectId};

/// `workspace.json`: the marker of the shared area.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct WorkspaceFile {
    pub format: String,
    pub format_version: u32,
}

/// `project.json`: one project's identity and task counter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ProjectFile {
    pub format_version: u32,
    pub id: ProjectId,
    pub name: String,
    #[serde(with = "crate::clock::serde_utc")]
    pub created_at: DateTime<Utc>,
    pub next_task_id: i64,
    /// The default epics were offered to this project. Set once, so a default
    /// epic that was deleted is not created again. Absent in older files.
    #[serde(default)]
    pub default_epics_seeded: bool,
    /// The number of the next question (`Q-<n>`). It only increases. Absent in older files,
    /// which read it as 1.
    #[serde(default = "first_question_id")]
    pub next_question_id: i64,
    /// The list of versions that an earlier build kept here. Read and ignored; never written
    /// again: the versions are the files in `docs/release/`.
    #[serde(default, skip_serializing)]
    pub versions: Option<serde_json::Value>,
    /// The project's release version; `null` or absent when none is set. It names a file in
    /// `docs/release/`; while that file is missing the project has no release version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_version: Option<String>,
}

fn first_question_id() -> i64 {
    1
}

/// One option of a decision request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Choice {
    pub id: String,
    pub label: String,
}

/// One human-readable history entry, stored only in TASK.md.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryRecord {
    #[serde(with = "crate::clock::serde_utc")]
    pub at: DateTime<Utc>,
    pub reason: String,
    /// Who wrote the entry when it was not its agent or a person: `orchestrator`. Entries
    /// without it read and write as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// An answer to a decision request of an earlier version, kept in `task.json` as a record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RequestAnswer {
    pub request_id: String,
    pub actor: Actor,
    pub choice_id: Option<String>,
    pub choice_label: Option<String>,
    pub text: Option<String>,
    #[serde(with = "crate::clock::serde_utc")]
    pub at: DateTime<Utc>,
}

/// A decision a subagent made in the user's place; it is written to the history as one entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub question: String,
    pub choice: String,
    pub reason: String,
    /// `subagent:NAME`.
    pub decided_by: String,
    /// The code, documents, and past questions the decision rests on.
    pub basis: Vec<String>,
}
