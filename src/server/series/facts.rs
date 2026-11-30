//! What the series looks at: the epic's cards in wave order, and how their runs stand.

use std::collections::{HashMap, HashSet};

use super::decide::{Card, Run};
use crate::domain::{Assignee, Column};
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::validate::EpicId;
use crate::rap::RapStore;

pub(super) struct Facts {
    /// The waves in order; cards that no wave names follow, one each, in board order.
    pub waves: Vec<Vec<i64>>,
    pub cards: HashMap<i64, Card>,
}

pub(super) fn gather(
    files: &FileStore,
    rap: &RapStore,
    project: &crate::domain::ProjectId,
    epic: &EpicId,
) -> Result<Facts, CliError> {
    let snapshot = files.board(project)?;
    let view = snapshot
        .epics
        .iter()
        .find(|candidate| candidate.id == *epic)
        .ok_or_else(|| CliError::EpicNotFound {
            id: epic.as_str().to_owned(),
        })?;
    let mut members: Vec<_> = snapshot
        .tasks
        .iter()
        .filter(|task| task.epic_id.as_deref() == Some(epic.as_str()))
        .collect();
    members.sort_by_key(|task| (task.position, task.id));
    let mut waves = if view.waves_error {
        Vec::new()
    } else {
        view.waves.clone()
    };
    let named: HashSet<i64> = waves.iter().flatten().copied().collect();
    waves.extend(
        members
            .iter()
            .filter(|task| !named.contains(&task.id))
            .map(|task| vec![task.id]),
    );
    let mut cards = HashMap::new();
    for task in members {
        let human = task.assignee == Assignee::Human;
        let runnable_lane = matches!(task.task_status, Column::Todo | Column::Doing) && !human;
        let has_tool = !runnable_lane
            || files
                .task_agent_tool(project, task.id)?
                .is_some_and(|tool| {
                    matches!(tool.as_str(), "claude-code" | "codex")
                        || tool.starts_with(crate::providers::TOOL_PREFIX)
                });
        let run = rap
            .board_run_state(project.as_str(), task.id)
            .map_err(|e| CliError::DatabaseError {
                reason: e.to_string(),
            })?;
        let work_id = run.work_id;
        let waiting = match (run.state, run.ended_at, run.exit_code, work_id) {
            ("queued", Some(_), Some(code), Some(work)) if code != 0 => rap
                .work_waiting_reason(work)
                .map_err(|e| CliError::DatabaseError {
                    reason: e.to_string(),
                })?,
            _ => None,
        };
        let run = match run.state {
            // A failed run waits for its retry; a rate limit is only a wait.
            "queued" if run.exit_code.is_some_and(|code| code != 0) => match waiting.as_deref() {
                Some("rate_limited") => Run::Active,
                _ => Run::Retrying {
                    exit_code: run.exit_code.unwrap_or(-1),
                },
            },
            "queued" | "running" => Run::Active,
            "ended" => Run::Ended {
                exit_code: run.exit_code,
                stopped: run.stopped,
            },
            _ => Run::None,
        };
        cards.insert(
            task.id,
            Card {
                lane: task.task_status,
                agent_status: task.agent_status,
                human,
                draft: task.draft.is_some(),
                archived: task.archived_at.is_some(),
                has_tool,
                awaiting_answer: task.awaiting_answer,
                run,
                work_id,
            },
        );
    }
    Ok(Facts { waves, cards })
}
