//! Delivering the notes of a card that has not run from the board yet, in the Backlog or Todo:
//! such a card is still a plan, so the board starts a session of the planning agent (the first
//! agent with the planning role) that revises the card to follow the notes, and leaves the
//! card's own agent alone. The session is the planning run of the note that started it (a run
//! owned by that request), runs in plan mode, and never implements, moves, or starts the card.
//! Every pending note of the card goes into its first message and is recorded delivered with way
//! `plan`. The card's run log shows the run among the card's runs (see `run_log::card`).

use crate::business::decisions::record::DeliveryWay;
use crate::business::store::bindings::resolve_project;
use crate::business::store::{FileStore, PlanningAgent};
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::server::api::request_plan_detail::Baseline;
use crate::server::runs::agent::provider_for_tool;
use crate::server::runs::blockers::{RunBlock, run_blocker};
use crate::server::runs::brief::note_plan_brief;
use crate::server::runs::note_resume::Held;
use crate::server::runs::notes::{mark_delivered, pending_notes};
use crate::server::runs::{RUN_START_LOCK, now_secs};
use crate::system::scheduler::Provider;
use crate::system::store::{NewWork, WorkId, WorkKind};

/// The planning agent and the provider of its tool, or why the board cannot start it.
fn planning_agent(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
) -> Result<(String, Provider), Held> {
    match files.planning_agent(project) {
        Ok(PlanningAgent::Ready { agent_id, tool }) => {
            match provider_for_tool(&state.shared, Some(&tool)) {
                Some(provider) => Ok((agent_id, provider)),
                None => Err(no_tool()),
            }
        }
        Ok(PlanningAgent::NoTool { .. }) => Err(no_tool()),
        Err(crate::error::CliError::NoAgentForRole { .. }) => Err(Held {
            english: "No agent has the planning role, so the board could not start one to revise this card. Give an agent the planning role in settings; until then the note waits for the card's first run.".to_owned(),
            japanese: "計画の役割を持つエージェントがいないため、このカードを見直すエージェントを起動できませんでした。設定でエージェントに計画の役割を付けてください。それまで、この依頼はカードを最初に実行するときに渡します。".to_owned(),
        }),
        Err(error) => Err(Held {
            english: format!("The board could not start the planning agent: {error}"),
            japanese: format!("計画用のエージェントを起動できませんでした: {error}"),
        }),
    }
}

fn no_tool() -> Held {
    Held {
        english: "The planning agent has no tool that can run, so the board could not start it to revise this card. Choose a tool for it in settings; until then the note waits for the card's first run.".to_owned(),
        japanese: "計画用のエージェントに実行できるツールがないため、このカードを見直すエージェントを起動できませんでした。設定でツールを選んでください。それまで、この依頼はカードを最初に実行するときに渡します。".to_owned(),
    }
}

/// Starts the planning session for the pending notes of card `task_id`, as the planning run of
/// the note `note_id`. Returns its work item, `None` when a planning run started for another
/// note meanwhile took this one too, or why the board started nothing; the notes then stay
/// pending for the card's first run, and the card's history says why.
pub(super) fn deliver(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
    note_id: &str,
) -> Result<Option<WorkId>, Held> {
    let (agent_id, provider) = planning_agent(state, files, project)?;
    let failed = |error: String| Held {
        english: format!("The board could not start the planning agent: {error}"),
        japanese: format!("計画用のエージェントを起動できませんでした: {error}"),
    };
    let (name, workspace) = resolve_project(files, project).map_err(|e| failed(e.to_string()))?;
    let task = crate::system::runs::state::view::task(files, project, task_id)
        .map_err(|e| failed(e.to_string()))?;
    let _guard = RUN_START_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let notes = pending_notes(files, project, task_id);
    if notes.is_empty() {
        return Ok(None);
    }
    if let Some(RunBlock::Refused(reason)) = run_blocker(
        state,
        &workspace,
        provider,
        (project, &agent_id),
        now_secs(),
    ) {
        return Err(failed(reason));
    }
    let texts: Vec<String> = notes.iter().map(|n| n.body.clone()).collect();
    let brief = crate::content_language::with_instruction(
        &state.shared,
        note_plan_brief(&name, task_id, &task.title, &task.description, &texts),
    );
    let baseline = Baseline::of(files, project).map_err(|e| failed(e.to_string()))?;
    let store = &state.runtime.store;
    let item = store
        .create_work(NewWork {
            project_id: project.as_str(),
            workspace: &workspace,
            kind: WorkKind::Task,
            parent_epic_id: None,
            title: &format!("Revise card #{task_id} for note {note_id}"),
            rank: 0,
        })
        .map_err(|e| failed(e.to_string()))?;
    store
        .link_request_run(
            item.id,
            project.as_str(),
            note_id,
            &brief,
            &baseline.encode(),
        )
        .map_err(|e| failed(e.to_string()))?;
    state
        .runtime
        .scheduler
        .configure_agent_work(item.id, provider, true, Some(&agent_id))
        .map_err(|e| failed(e.to_string()))?;
    state.runtime.enqueue_manual_run(item.id);
    state.runtime.wake_worker();
    mark_delivered(files, project, &notes, DeliveryWay::Plan);
    files.note_board_history(
        project,
        task_id,
        "A note arrived before this card ran, so the board started the planning agent to revise the card. The card's own agent was not started.",
        "カードを実行する前に依頼が届いたため、ボードが計画用のエージェントを起動して、依頼に沿ってカードを見直しています。カードの実行エージェントは起動していません。",
        crate::clock::now(),
    );
    Ok(Some(item.id))
}
