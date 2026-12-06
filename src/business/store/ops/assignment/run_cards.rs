//! The cards a board run works on, and how they narrow what the session is shown.

use super::{AgentScope, RunScope};
use crate::business::store::model::TaskView;

/// The cards a board run works on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunCards {
    /// The run of one card.
    Card(i64),
    /// The run of an epic: every card of that epic.
    Epic(String),
}

impl RunCards {
    /// The cards the run of a verified connection works on; `None` for a run without cards.
    pub fn of_run(run: Option<&RunScope>) -> Option<RunCards> {
        match run? {
            RunScope::Card { task_id } if *task_id > 0 => Some(RunCards::Card(*task_id)),
            RunScope::Epic { epic_id } => Some(RunCards::Epic(epic_id.clone())),
            _ => None,
        }
    }

    /// Whether a task with this ID and epic is one of the run's cards.
    pub fn covers(&self, task_id: i64, epic_id: Option<&str>) -> bool {
        match self {
            RunCards::Card(id) => *id == task_id,
            RunCards::Epic(epic) => epic_id == Some(epic.as_str()),
        }
    }
}

impl AgentScope {
    /// Whether the session works for cards and the task is not one of them. A session that was
    /// not started for cards keeps every task.
    pub fn excludes(&self, task_id: i64, epic_id: Option<&str>) -> bool {
        self.cards
            .as_ref()
            .is_some_and(|cards| !cards.covers(task_id, epic_id))
    }

    /// Whether the task is the session's to take up: it belongs to the session's agent and is
    /// not left out by the session's cards.
    pub fn takes(&self, task: &TaskView) -> bool {
        self.owns(task.agent_id.as_deref()) && !self.excludes(task.id, task.epic_id.as_deref())
    }
}
