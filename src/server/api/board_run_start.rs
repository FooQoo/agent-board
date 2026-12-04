//! Starting a run from a board card: the one path behind "Run now", a queued run, the epic
//! series, and a request's implementation. A card that ran before resumes its saved session.

use crate::domain::{Assignee, ProjectId};
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::bindings::resolve_project;
use crate::file_store::model::TaskView;
use crate::runtime::scheduler::Provider;
use crate::runtime::{RuntimeError, WorkId};
use crate::server::AppState;

use super::card_session::{CardRun, choose_session, enqueue_card_run};
use super::card_workspace::card_workspace;
use super::runtime::now_secs;
use super::runtime_bridge::{RUN_NOW_LOCK, RunBlock, provider_for_tool, run_blocker_except};
pub(crate) mod options;
use crate::server::epic_order::order_blocker;
pub(crate) use options::StartOptions;
use options::{start_blocker, waiting_work};

/// Why a card's run was not started.
#[derive(Debug)]
pub(crate) enum StartError {
    Cli(CliError),
    Runtime(RuntimeError),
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

impl StartError {
    /// Why the run was not started, for a history entry or a note the board saves in `lang`.
    /// A refusal whose kind fixes its meaning gets its own Japanese sentence; a busy slot or
    /// workspace, a failed workspace, and an error keep their text, which can carry the output
    /// of git or the runtime.
    pub(crate) fn reason_in(&self, lang: crate::nudge::Lang) -> String {
        use crate::nudge::Lang;
        match (self, lang) {
            (StartError::Refused { reason, .. }, Lang::En) => reason.clone(),
            (StartError::Refused { kind, reason }, Lang::Ja) => match kind {
                Refusal::NotAi => {
                    "このタスクは人の担当です。実行するにはエージェントの担当にしてください。"
                        .to_owned()
                }
                Refusal::NoAgentForRole => {
                    "実行の役割を持つエージェントがいません。設定でエージェントに実行の役割を付けてください。"
                        .to_owned()
                }
                Refusal::AgentDeleted => {
                    "このタスクのエージェントは削除されています。別のエージェントを選んでください。"
                        .to_owned()
                }
                Refusal::NoTool => {
                    "このタスクのエージェントにツールが設定されていません。設定でツールを選んでください。"
                        .to_owned()
                }
                Refusal::Order(blocker) => {
                    format!("エピックでこのカードより前のカード #{blocker} が完了していません。")
                }
                Refusal::Busy | Refusal::Workspace => reason.clone(),
            },
            (StartError::Cli(error), _) => error.to_string(),
            (StartError::Runtime(error), _) => error.to_string(),
        }
    }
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

/// The live agent and provider that runs `task` when a person chose `chosen` for this run, or
/// the card's own agent without a choice. The chosen agent must be live, have the execution
/// role, and have a tool that can run; the reason of a refusal names what is missing.
pub(crate) fn resolve_run_agent(
    files: &FileStore,
    project: &ProjectId,
    task: &TaskView,
    chosen: Option<&str>,
) -> Result<(String, Provider), StartError> {
    let Some(id) = chosen else {
        return resolve_card_agent(files, project, task);
    };
    if task.assignee != Assignee::Ai {
        return Err(refused(
            Refusal::NotAi,
            "This task is assigned to a person; assign it to an agent to run it.",
        ));
    }
    let agent = files
        .registered_agent(project, id)
        .map_err(StartError::Cli)?
        .ok_or_else(|| refused(Refusal::AgentDeleted, format!("Agent {id} does not exist.")))?;
    if !agent.roles.has(crate::file_store::AgentRole::Execution) {
        return Err(refused(
            Refusal::NoAgentForRole,
            format!("Agent {id} does not have the execution role."),
        ));
    }
    let provider =
        provider_for_tool(files.shared_dir(), agent.tool.as_deref()).ok_or_else(|| {
            refused(
                Refusal::NoTool,
                format!("Agent {id} has no tool set; choose a tool for it in settings."),
            )
        })?;
    Ok((agent.id, provider))
}

/// Bridge a board card into `agboard.db`, authorize its direct execution, and queue it. The checks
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
    let options = StartOptions {
        queue_when_busy,
        order,
        ..StartOptions::DEFAULT
    };
    start_card_run_with(state, project, task_id, &options)
}

/// Starts the run of a card as `options` say.
pub(crate) fn start_card_run_with(
    state: &AppState,
    project: &ProjectId,
    task_id: i64,
    options: &StartOptions<'_>,
) -> Result<WorkId, StartError> {
    let files = FileStore::open(&state.shared);
    let task = files.task(project, task_id).map_err(StartError::Cli)?;
    if options.order == Order::Keep
        && let Some(blocker) = order_blocker(&files, project, task_id).map_err(StartError::Cli)?
    {
        return Err(refused(
            Refusal::Order(blocker),
            format!("Card #{blocker}, which comes before this card in its epic, is not done."),
        ));
    }
    let (project_name, repo) = resolve_project(&files, project).map_err(StartError::Cli)?;
    let (agent_id, provider) = resolve_run_agent(&files, project, &task, options.agent)?;
    let takeover = options.takes_over();
    // A card that is running is refused before it gets a worktree. The checks run
    // again under the lock below.
    if let Some(reason) = start_blocker(state, project, task_id, takeover) {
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
    if let Some(reason) = start_blocker(state, project, task_id, takeover) {
        return Err(refused(Refusal::Busy, reason));
    }
    // A run that only waits to start gives way to the run of another agent a person or the board
    // chose. It keeps the workspace reserved, so the checks leave its reservation out, and it is
    // given up only once everything else is ready to enqueue the new run.
    let waiting = if takeover {
        waiting_work(state, project, task_id)
    } else {
        None
    };
    match run_blocker_except(
        state,
        &workspace,
        provider,
        (project, &agent_id),
        now_secs(),
        waiting,
    ) {
        Some(RunBlock::Busy(_)) if options.queue_when_busy => {}
        Some(block) => return Err(refused(Refusal::Busy, block.into_reason())),
        None => {}
    }
    // The card keeps the agent a person chose for this run, so the next run, and the epic it
    // belongs to, continue with it. A card that cannot change its agent now (a card of its epic
    // is running) still runs with the chosen agent this once. A run the board hands to another
    // agent by itself leaves the card's agent alone: its one history line says what happened.
    if options.agent.is_some()
        && options.recovery.is_none()
        && task.agent_id.as_deref() != Some(agent_id.as_str())
    {
        let _ = files.assign_task_agent(project, task_id, Some(&agent_id), crate::clock::now());
    }
    // A card that ran before, stopped or not, resumes its saved session when the same agent
    // runs it again (see `card_session`).
    let choice = choose_session(state, project, task_id, provider, &agent_id)
        .map_err(StartError::Runtime)?;
    // Why the run stopped, as the run state derived it, becomes a short note in the first
    // message and one line in the card's history (see `resume_note`).
    let note = super::resume_note::note_for(state, project, &task, provider, options.recovery);
    if let Some(work) = waiting {
        let _ = state.runtime.store.cancel_failed_board_run(work);
    }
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
            brief: None,
            note: note.as_ref(),
        },
        &choice,
    )
    .map_err(StartError::Runtime)
}
