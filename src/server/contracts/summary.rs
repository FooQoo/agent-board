//! `GET .../projects/{projectId}/summary`: everything the board and the monitor list need, and
//! nothing that is read only when a card opens (no body, no acceptance text, no history, no epic
//! document, no image bytes).

use serde::{Deserialize, Serialize};

use super::{PendingChoice, Version};
pub use crate::business::store::detail_version::DetailVersions;
use crate::domain::{Assignee, Column, RunState};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Summary {
    pub project: SummaryProject,
    /// The version of the whole Summary; it changes when any item below changes.
    pub version: Version,
    pub tasks: Vec<SummaryTask>,
    pub epics: Vec<SummaryEpic>,
    pub problems: Vec<SummaryProblem>,
    /// The open questions of the project, in ID order.
    pub questions: Vec<SummaryQuestion>,
    /// Open questions and requests in one shape, oldest first.
    pub messages: Vec<crate::business::decisions::message::Message>,
}

/// An open question: enough to list it; the full text is read with `GET …/messages/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SummaryQuestion {
    pub id: String,
    /// The first line of the question, up to 200 characters.
    pub title: String,
    pub recommended_choice_id: Option<String>,
    /// The unarchived tasks that wait on the question.
    pub referenced_by: Vec<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SummaryProject {
    pub id: String,
    pub name: String,
    /// The versions the project lists, in the order they were added.
    pub versions: Vec<String>,
    /// The version new work is planned for, when one is set.
    pub release_version: Option<String>,
}

/// A task without `description`, `body`, `history` and the acceptance text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SummaryTask {
    pub id: i64,
    pub title: String,
    pub task_status: Column,
    pub agent_status: RunState,
    pub assignee: Assignee,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_agent: Option<crate::business::store::projection::AssignedAgent>,
    pub draft: Option<crate::domain::Draft>,
    #[serde(default)]
    pub external_edit: bool,
    pub position: i64,
    pub epic_id: Option<String>,
    pub acceptance: AcceptanceCount,
    /// The conditions cannot be read from the frontmatter; the full text is then the body.
    pub acceptance_error: bool,
    /// The version the task is planned for; `null` when unplanned.
    pub planned_version: Option<String>,
    /// When the task was created.
    pub created_at: String,
    pub updated_at: String,
    /// The task refers to an open question; any assignee, lane, or run state, never archived.
    pub awaiting_answer: bool,
    pub pending_request_id: Option<String>,
    pub pending_reason: Option<String>,
    pub pending_choices: Vec<PendingChoice>,
    /// The questions the task refers to, and those of them still open.
    pub question_ids: Vec<String>,
    pub open_question_ids: Vec<String>,
    /// For a Todo card of an ordered epic, the first unfinished card of the waves before its own,
    /// which keeps it from running yet; absent when nothing does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting_for: Option<i64>,
    /// A person may take the card back to the Backlog: a Todo card nobody has started.
    pub can_return_to_backlog: bool,
    pub task_status_changed_at: String,
    pub agent_status_changed_at: String,
    /// Why the card is in its run state, for a card the board runs: the state in `agentStatus`
    /// is derived from the scheduler's facts, and this says the reason, the time, and whether a
    /// session may take the card up. Absent for a card without a run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_state: Option<crate::domain::RunStateInfo>,
    /// The first-run guide's sample identity; absent for ordinary cards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onboarding_sample: Option<OnboardingSampleRef>,
    pub detail_versions: DetailVersions,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct OnboardingSampleRef {
    pub run_id: String,
    pub ordinal: u8,
}

/// Completed and total acceptance conditions, for the card's progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcceptanceCount {
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SummaryEpic {
    pub id: String,
    pub name: String,
    /// `#RRGGBB`.
    pub color: String,
    pub draft: Option<crate::domain::Draft>,
    /// The epic's task order as waves of task IDs; empty when it sets none. The tasks of a wave can run in parallel.
    pub waves: Vec<Vec<i64>>,
    /// The stored order cannot be read, so it is ignored.
    pub waves_error: bool,
    pub progress: SummaryEpicProgress,
    pub detail_versions: EpicDetailVersions,
}

/// How many of an epic's tasks are in each group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SummaryEpicProgress {
    /// The plans in the Backlog; left out while there are none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub backlog: u32,
    pub todo: u32,
    pub doing: u32,
    pub done: u32,
    pub archived: u32,
    pub total: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// An epic has a document and no history of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct EpicDetailVersions {
    pub document: Version,
}

/// A format defect in a shared file, as in the board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SummaryProblem {
    pub file: String,
    pub field: String,
    pub reason: String,
}
