//! The checks of a manual or automatic run: the provider's usage limit, the workspace, and the
//! agent's session limit.

use std::path::Path;

use crate::business::store::model::TaskView;
use crate::domain::{Column, ProjectId};
use crate::runtime::scheduler::{Hold, Provider};
use crate::server::AppState;

/// Why a run cannot start now: a running session holds the slot or workspace (`Busy`, so the
/// run can wait its turn), or something else stops it and waiting would not help (`Refused`).
pub(crate) enum RunBlock {
    Busy(String),
    Refused(String),
}

impl RunBlock {
    pub(crate) fn into_reason(self) -> String {
        match self {
            RunBlock::Busy(reason) | RunBlock::Refused(reason) => reason,
        }
    }
}

/// When the usage limit of `provider` ends (Unix seconds), while it holds at `now`.
pub(crate) fn provider_limited_until(
    state: &AppState,
    provider: Provider,
    now: i64,
) -> Option<i64> {
    let provider = provider.as_str();
    let retry_at: Option<i64> = state
        .runtime
        .store
        .read(|conn| {
            use rusqlite::OptionalExtension;
            Ok(conn
                .query_row(
                    "SELECT retry_at FROM scheduler_provider_wait WHERE provider = ?1",
                    [provider],
                    |row| row.get(0),
                )
                .optional()?)
        })
        .ok()
        .flatten();
    retry_at.filter(|until| *until > now)
}

/// The agent, workspace, and provider checks of a manual run.
pub(crate) fn run_blocker(
    state: &AppState,
    workspace: &Path,
    provider: Provider,
    agent: (&ProjectId, &str),
    now: i64,
) -> Option<RunBlock> {
    run_blocker_except(state, workspace, provider, agent, now, None)
}

/// [`run_blocker`] without the workspace reservation of the work item `except`, the run that
/// waits to start and gives way to the one asked about.
pub(crate) fn run_blocker_except(
    state: &AppState,
    workspace: &Path,
    provider: Provider,
    agent: (&ProjectId, &str),
    now: i64,
    except: Option<i64>,
) -> Option<RunBlock> {
    let canonical = std::fs::canonicalize(workspace).ok()?;
    let provider_str = provider.as_str();
    if let Some(until) = provider_limited_until(state, provider, now) {
        return Some(RunBlock::Refused(format!(
            "Provider {provider_str} is rate-limited until unix {until}."
        )));
    }
    match state
        .runtime
        .scheduler
        .run_hold_except(agent.0, agent.1, &canonical, except)
    {
        Ok(Some(Hold::Capacity(reason))) => return Some(RunBlock::Busy(reason)),
        Ok(Some(Hold::Reserved(reason))) => return Some(RunBlock::Refused(reason)),
        Ok(None) => {}
        Err(_) => return None,
    }
    None
}

/// Why a run cannot start because work for the same task is already queued or running.
pub(crate) fn duplicate_run_blocker(
    state: &AppState,
    project_id: &ProjectId,
    task_id: i64,
) -> Option<String> {
    match state
        .runtime
        .store
        .board_run_state(project_id.as_str(), task_id)
    {
        Ok(run) if run.state == "queued" => Some("This task is already queued to run.".to_owned()),
        Ok(run) if run.state == "running" => Some("This task is already running.".to_owned()),
        Ok(_) => None,
        Err(error) => Some(error.to_string()),
    }
}

/// Why the card cannot run where it is: only a card in Todo or Doing runs. A card in the Backlog
/// is a plan a person has not sent yet, a card in Done is finished, and an archived card is put
/// away; the epic's run leaves out the same cards.
pub(crate) fn lane_blocker(task: &TaskView) -> Option<&'static str> {
    if task.archived_at.is_some() {
        return Some("This card is archived; restore it to run it.");
    }
    match task.task_status {
        Column::Backlog => Some("This card is in the Backlog; send it to Todo to run it."),
        Column::Done => Some("This card is done; move it back to Doing to run it again."),
        Column::Todo | Column::Doing => None,
    }
}
