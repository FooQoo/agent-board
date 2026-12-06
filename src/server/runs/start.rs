//! Starting a run from a board card: the one path behind "Run now", a queued run, the epic
//! series, and a request's implementation. A card that ran before resumes its saved session.

use crate::business::store::FileStore;
use crate::business::store::bindings::resolve_project;
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::server::AppState;
use crate::server::epic_order::order_blocker;
use crate::system::cleanup::{Ended, RunEnd};
use crate::system::{store::RuntimeError, store::WorkId};

use super::agent::resolve_run_agent;
use super::blockers::{RunBlock, run_blocker_except};
use super::enqueue::{enqueue_prepared, prepare_card_run};
use super::session::{CardRun, choose_session};
use super::workspace::card_workspace;
use super::{RUN_START_LOCK, now_secs};

pub(crate) mod options;
mod reason;
pub(crate) use options::{Alone, StartOptions};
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

#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// The card is in the Backlog or Done, or archived: only a card in Todo or Doing runs.
    Lane,
    /// The card belongs to this planned epic, whose run does its cards, and nobody asked to run
    /// it alone (`epic_run_required`).
    EpicRun(String),
}

/// Whether a start keeps to the order of the card's epic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    Keep,
    /// A person chose to run the card out of order.
    Ignore,
}

pub(super) fn refused(kind: Refusal, reason: impl Into<String>) -> StartError {
    StartError::Refused {
        kind,
        reason: reason.into(),
    }
}

/// A person starts the card's run, on the board page or through an orchestrator chat: the run
/// waits for a free slot or workspace instead of being refused, keeps to the epic's order unless
/// `order` says the person chose otherwise, and runs with `agent` when the person chose one.
/// What the board counted against the card starts over, and a run out of order is recorded in
/// the card's history.
pub(crate) fn start_by_person(
    state: &AppState,
    project: &ProjectId,
    task_id: i64,
    order: Order,
    agent: Option<&str>,
    alone: Alone,
) -> Result<WorkId, StartError> {
    let options = StartOptions {
        queue_when_busy: true,
        order,
        agent,
        recovery: None,
        alone,
    };
    let work = start_card_run_with(state, project, task_id, &options)?;
    // What the board counted against the card starts again: a person took it up.
    crate::server::recovery::person_acted(state, project, task_id);
    if order == Order::Ignore {
        let files = FileStore::open(&state.shared);
        let _ = files.add_localized_history(
            project,
            task_id,
            "A person ran this card out of the order of its epic.",
            "人が、エピックの順番を無視してこのカードを実行しました。",
            crate::clock::now(),
        );
    }
    Ok(work)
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
    let task = crate::system::runs::state::view::task(&files, project, task_id)
        .map_err(StartError::Cli)?;
    if let Some(reason) = super::blockers::lane_blocker(&task) {
        return Err(refused(Refusal::Lane, reason));
    }
    let forced = forced_alone(state, project, &task, options.alone)?;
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
    let workspace = card_workspace(state, project, task_id, &task.title, &repo).map_err(|e| {
        // At the worktree limit the card waits, as it does for a session slot.
        let kind = if e.waits {
            Refusal::Busy
        } else {
            Refusal::Workspace
        };
        refused(kind, e.reason)
    })?;
    // A card that ran before, stopped or not, resumes its saved session when the same agent
    // runs it again (see `session`).
    let choice = choose_session(state, project, task_id, provider, &agent_id)
        .map_err(StartError::Runtime)?;
    // Why the run stopped, as the run state derived it, becomes a short note in the first
    // message and one line in the card's history (see `resume_note`).
    let note = super::resume_note::note_for(state, project, &task, provider, options.recovery);
    let run = CardRun {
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
        forced,
    };
    // What git and the earlier logs say is read here too, before the lock.
    let prepared = prepare_card_run(state, &run, &choice);
    let _guard = RUN_START_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(reason) = start_blocker(state, project, task_id, takeover) {
        return Err(refused(Refusal::Busy, reason));
    }
    // A card moved out of Todo or Doing meanwhile does not run.
    let now = crate::system::runs::state::view::task(&files, project, task_id)
        .map_err(StartError::Cli)?;
    if let Some(reason) = super::blockers::lane_blocker(&now) {
        return Err(refused(Refusal::Lane, reason));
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
    // The run that waits gives way to this one. One that started meanwhile keeps the card, so a
    // second run is never queued beside it.
    if let Some(work) = waiting {
        let ended = state
            .runtime
            .end_run(&files, WorkId(work), RunEnd::Replaced)
            .map_err(StartError::Runtime)?;
        if ended != Ended::Released {
            return Err(refused(
                Refusal::Busy,
                "The card's run has just started.".to_owned(),
            ));
        }
    }
    let work = enqueue_prepared(state, &run, &choice, prepared).map_err(StartError::Runtime)?;
    if forced && let Some(epic) = task.epic_id.as_deref() {
        let _ = files.add_localized_history(
            project,
            task_id,
            &format!(
                "A person explicitly asked to run this card alone, outside the run of its epic {epic}."
            ),
            &format!(
                "人の明示的な指示で、エピック {epic} の実行とは別に、このカードを単独で実行しました。"
            ),
            crate::clock::now(),
        );
    }
    Ok(work)
}

/// The planned epic of a card, whose run does its cards: any epic but the open-ended `BUG` and
/// `ENHANCEMENT`, which only sort cards. `None` for a card outside an epic.
fn planned_epic(task: &crate::business::store::model::TaskView) -> Option<&str> {
    task.epic_id
        .as_deref()
        .filter(|epic| !crate::domain::is_open_ended_epic(epic))
}

/// Applies the rule that a planned epic's card runs in its epic's run, as `alone` says. A new
/// start alone of such a card is refused unless a person explicitly asked for it; a run that
/// continues a forced run of the card is not new. Returns whether this start is a forced one, to
/// be marked on its run.
fn forced_alone(
    state: &AppState,
    project: &ProjectId,
    task: &crate::business::store::model::TaskView,
    alone: Alone,
) -> Result<bool, StartError> {
    let Some(epic) = planned_epic(task) else {
        return Ok(false);
    };
    match alone {
        Alone::Unchecked => Ok(false),
        Alone::Forced => Ok(true),
        Alone::Checked => {
            let continues = state
                .runtime
                .store
                .card_run_forced(project.as_str(), task.id)
                .map_err(StartError::Runtime)?;
            if continues {
                return Ok(false);
            }
            Err(refused(
                Refusal::EpicRun(epic.to_owned()),
                format!(
                    "Card #{} belongs to the epic {epic}, whose cards run together in the epic's run. Start the epic's run on the board. Run the card alone with --force only when the user explicitly asks for this card to run alone.",
                    task.id
                ),
            ))
        }
    }
}
