//! The run of an epic in the recovery: which epics stopped, how they are started again, and what
//! the answer to the question of an epic does. The epic stands in for a card: its first card
//! left to do carries the question and the history lines, and its run key is the owner the
//! ledger counts for.

use std::collections::HashMap;

use super::{Stopped, leave_stopped};
use crate::business::store::FileStore;
use crate::business::store::reader::ProjectSnapshot;
use crate::business::store::validate::EpicId;
use crate::domain::{ProjectId, RunFacts};
use crate::server::AppState;
use crate::server::epic_run::{epic_card_facts, gather_from};
use crate::server::runs::epic_start::{Ask, StartFail, start as start_run};
use crate::server::runs::resume_note::{Recovery, Stop};
use crate::server::runs::start::options::release_waiting_run;
use crate::system::runs::state::{CardKey, derive};
use crate::system::{runs::RunOwner, store::WorkId};

/// The epic of a stopped run.
#[derive(Clone)]
pub(in crate::server) struct EpicRun {
    pub id: EpicId,
    pub name: String,
    /// The key the epic's run goes by; the owner of its recovery.
    pub key: i64,
    /// The acceptance conditions of the cards left to do that are not met: their IDs and texts.
    pub unmet: Vec<(String, String)>,
}

/// Adds each epic of the project whose run stopped for a reason the recovery may undo.
pub(super) fn collect(
    state: &AppState,
    project: &ProjectId,
    view: &ProjectSnapshot,
    runs: &HashMap<CardKey, RunFacts>,
    now: i64,
    out: &mut Vec<Stopped>,
) {
    let Ok(rows) = state.runtime.store.epic_runs_of(project.as_str()) else {
        return;
    };
    for row in rows {
        let Some(run) = runs.get(&(project.to_string(), row.run_key)) else {
            continue;
        };
        let Ok(id) = EpicId::normalize(&row.epic_id) else {
            continue;
        };
        let Ok(facts) = gather_from(view, &id) else {
            continue;
        };
        let info = derive(&epic_card_facts(&facts), Some(run), now);
        let remaining = facts.remaining();
        let awaiting = remaining.iter().any(|n| facts.cards[n].awaiting_answer);
        let Some(task) = remaining
            .first()
            .and_then(|n| view.tasks.iter().find(|task| task.id == *n))
        else {
            continue;
        };
        if awaiting || !super::reason_wanted(&info) {
            continue;
        }
        let unmet = remaining
            .iter()
            .flat_map(|n| {
                facts.cards[n]
                    .conditions
                    .iter()
                    .filter(|item| !item.done)
                    .map(move |item| (format!("{} (card {n})", item.id), item.text.clone()))
            })
            .collect();
        let progress = view
            .tasks
            .iter()
            .filter(|task| task.epic_id.as_deref() == Some(id.as_str()))
            .map(super::step::progress_of)
            .sum();
        out.push(Stopped {
            project: project.clone(),
            task: task.clone(),
            info,
            progress,
            epic: Some(EpicRun {
                id,
                name: facts.name.clone(),
                key: row.run_key,
                unmet,
            }),
        });
    }
}

/// Starts the epic's next run as a recovery, with `agent` when it is not the cards' own.
pub(super) fn start(
    state: &AppState,
    epic: &EpicRun,
    project: &ProjectId,
    agent: Option<&str>,
    recovery: &Recovery,
    stop: &Stop<'_>,
) -> Result<(), String> {
    let ask = Ask {
        agent,
        note: None,
        answers: None,
        recovery: Some((recovery, stop)),
    };
    match start_run(state, project, &epic.id, ask) {
        Ok(_) => {
            state.runtime.wake_worker();
            Ok(())
        }
        Err(StartFail::Refused(reason)) => Err(reason),
        Err(StartFail::Cli(error)) => Err(error.to_string()),
        Err(StartFail::Runtime(error)) => Err(error.to_string()),
    }
}

/// Says in the history of the epic's first open card what the board did.
fn say(state: &AppState, project: &ProjectId, epic: &EpicId, english: &str, japanese: &str) {
    let files = FileStore::open(&state.shared);
    let Ok(snapshot) = crate::system::runs::state::view::board(&files, project) else {
        return;
    };
    if let Ok(facts) = gather_from(&snapshot, epic)
        && let Some(card) = facts.remaining().first()
    {
        files.note_board_history(project, *card, english, japanese, crate::clock::now());
    }
}

/// The epic whose run goes by `key`, while it exists.
fn epic_of(state: &AppState, project: &ProjectId, key: i64) -> Option<EpicId> {
    let epic = state
        .runtime
        .store
        .epic_of_run_key(project.as_str(), key)
        .ok()??;
    EpicId::normalize(&epic).ok()
}

/// Starts the epic's run again after the answer, with another agent when a person chose one.
pub(super) fn resume(state: &AppState, project: &ProjectId, key: i64, agent: Option<&str>) {
    let Some(epic) = epic_of(state, project, key) else {
        return;
    };
    // The run that gave up waits as a queued one; it gives way to the new run.
    release_waiting_run(state, project, key);
    let ask = Ask {
        agent,
        note: None,
        answers: None,
        recovery: None,
    };
    let started = super::answers::retry_busy(
        |fail| matches!(fail, StartFail::Cli(crate::error::CliError::DatabaseBusy)),
        super::answers::BUSY_WAIT,
        || start_run(state, project, &epic, ask),
    );
    let reason = match started {
        Ok(_) => {
            state.runtime.wake_worker();
            return;
        }
        Err(StartFail::Refused(reason)) => reason,
        Err(StartFail::Cli(error)) => error.to_string(),
        Err(StartFail::Runtime(error)) => error.to_string(),
    };
    let id = epic.as_str();
    say(
        state,
        project,
        &epic,
        &format!("The run of epic {id} could not be resumed after the answer: {reason}"),
        &format!("回答のあと、エピック {id} の実行を再開できませんでした: {reason}"),
    );
}

/// Leaves the epic's run stopped: it counts as stopped by a person.
pub(super) fn stop(state: &AppState, project: &ProjectId, key: i64) {
    let Some(epic) = epic_of(state, project, key) else {
        return;
    };
    let store = &state.runtime.store;
    if let Ok(run) = store.board_run_state_of(project.as_str(), &RunOwner::Epic(key))
        && let Some(work) = run.work_id
    {
        leave_stopped(state, WorkId(work), run.state == "queued");
    }
    let id = epic.as_str();
    say(
        state,
        project,
        &epic,
        &format!(
            "A person chose to stop here, so the board does not resume the run of epic {id} again."
        ),
        &format!("人が、ここで止めると選んだため、ボードはエピック {id} の実行を再開しません。"),
    );
}
