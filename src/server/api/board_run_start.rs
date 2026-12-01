//! Starting a run from a board card: the one path behind "Run now", a queued run, the epic
//! series, and a request's implementation. A card that ran before resumes its saved session.

use crate::domain::{Assignee, ProjectId};
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::bindings::resolve_project;
use crate::file_store::model::TaskView;
use crate::rap::scheduler::Provider;
use crate::rap::{RapError, WorkId};
use crate::server::AppState;

use super::card_session::{CardRun, choose_session, enqueue_card_run};
use super::card_workspace::card_workspace;
use super::rap::now_secs;
use super::rap_bridge::{
    RUN_NOW_LOCK, RunBlock, duplicate_run_blocker, provider_for_tool, run_blocker,
};
use crate::server::epic_order::order_blocker;

/// Why a card's run was not started.
#[derive(Debug)]
pub(crate) enum StartError {
    Cli(CliError),
    Rap(RapError),
    /// The card cannot run now. `kind` tells whether waiting helps.
    Refused {
        kind: Refusal,
        reason: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The card is assigned to a person, not an agent.
    NotAi,
    /// The card has no agent and no live agent has the execution role (`no_agent_for_role`).
    NoAgentForRole,
    /// The card's assigned agent was deleted (archived) or is no longer registered.
    AgentDeleted,
    /// The card's live agent has no runnable tool set.
    NoTool,
    /// A run of the card, a session slot, or the workspace is taken; it can start later.
    Busy,
    /// The card's workspace (its git worktree) could not be prepared.
    Workspace,
    /// A card before this one in its epic's order is not done (its id).
    Order(i64),
}

/// Whether a start keeps to the order of the card's epic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    Keep,
    /// A person chose to run the card out of order.
    Ignore,
}

fn refused(kind: Refusal, reason: impl Into<String>) -> StartError {
    StartError::Refused {
        kind,
        reason: reason.into(),
    }
}

/// The live agent and provider that will run `task`, or why it cannot run.
///
/// Shared by card starts and note-triggered resumes so both distinguish a missing execution role,
/// a deleted (archived) assignee, and a missing tool.
pub(crate) fn resolve_card_agent(
    files: &FileStore,
    project: &ProjectId,
    task: &TaskView,
) -> Result<(String, Provider), StartError> {
    if task.assignee != Assignee::Ai {
        return Err(refused(
            Refusal::NotAi,
            "This task is assigned to a person; assign it to an agent to run it.",
        ));
    }
    let agent = match files.execution_agent(project, task.agent_id.as_deref()) {
        Ok(Some(agent)) => agent,
        Ok(None) => {
            return Err(refused(
                Refusal::AgentDeleted,
                "This task's assigned agent was deleted; choose another agent for this task.",
            ));
        }
        Err(CliError::NoAgentForRole { .. }) => {
            return Err(refused(
                Refusal::NoAgentForRole,
                "No agent has the execution role; give an agent the execution role in settings.",
            ));
        }
        Err(error) => return Err(StartError::Cli(error)),
    };
    let provider =
        provider_for_tool(files.shared_dir(), agent.tool.as_deref()).ok_or_else(|| {
            refused(
                Refusal::NoTool,
                "This task has no agent with a tool set; choose a tool for its agent in settings.",
            )
        })?;
    Ok((agent.id, provider))
}

/// Bridge a board card into `rap.db`, authorize its direct execution, and queue it. The checks
/// and the enqueue hold one lock, so two starts of the same card cannot both pass.
pub(crate) fn start_board_run(
    state: &AppState,
    project: &ProjectId,
    task_id: i64,
) -> Result<WorkId, StartError> {
    start_card_run(state, project, task_id, false, Order::Keep)
}

/// [`start_board_run`], or with `queue_when_busy` a run that waits for a free slot or
/// workspace instead of being refused: it is accepted and shows as queued, and the scheduler
/// sweep starts it when the running session ends. Any other reason still refuses the run.
pub(crate) fn start_card_run(
    state: &AppState,
    project: &ProjectId,
    task_id: i64,
    queue_when_busy: bool,
    order: Order,
) -> Result<WorkId, StartError> {
    let files = FileStore::open(&state.shared);
    let task = files.task(project, task_id).map_err(StartError::Cli)?;
    if order == Order::Keep
        && let Some(blocker) = order_blocker(&files, project, task_id).map_err(StartError::Cli)?
    {
        return Err(refused(
            Refusal::Order(blocker),
            format!("Card #{blocker}, which comes before this card in its epic, is not done."),
        ));
    }
    let (project_name, repo) = resolve_project(&files, project).map_err(StartError::Cli)?;
    let (agent_id, provider) = resolve_card_agent(&files, project, &task)?;
    // A card that is running is refused before it gets a worktree. The checks run
    // again under the lock below.
    if let Some(reason) = duplicate_run_blocker(state, project, task_id) {
        return Err(refused(Refusal::Busy, reason));
    }
    // Git runs here, outside the lock: another start must not wait behind a fetch.
    let workspace =
        card_workspace(state, &files, project, task_id, &task.title, &repo).map_err(|e| {
            // At the worktree limit the card waits, as it does for a session slot.
            let kind = if e.waits {
                Refusal::Busy
            } else {
                Refusal::Workspace
            };
            refused(kind, e.reason)
        })?;
    let _guard = RUN_NOW_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(reason) = duplicate_run_blocker(state, project, task_id) {
        return Err(refused(Refusal::Busy, reason));
    }
    match run_blocker(
        state,
        &workspace,
        provider,
        (project, &agent_id),
        now_secs(),
    ) {
        Some(RunBlock::Busy(_)) if queue_when_busy => {}
        Some(block) => return Err(refused(Refusal::Busy, block.into_reason())),
        None => {}
    }
    // A card that ran before, stopped or not, resumes its saved session (see `card_session`).
    let choice = choose_session(state, project, task_id, provider).map_err(StartError::Rap)?;
    enqueue_card_run(
        state,
        &CardRun {
            project,
            project_name: &project_name,
            workspace: &workspace,
            task_id,
            title: &task.title,
            description: &task.description,
            rank: task.position,
            provider,
            agent_id: &agent_id,
            epic_id: task.epic_id.as_deref(),
            brief: None,
        },
        &choice,
    )
    .map_err(StartError::Rap)
}
