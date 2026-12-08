//! Giving the answers to the run of an epic.

use super::{Group, Outcome, RUNNING_GRACE, text_of};
use crate::business::store::FileStore;
use crate::domain::{ProjectId, RunState};
use crate::server::AppState;
use crate::server::runs::epic_start::{Ask, StartFail, start};
use crate::server::runs::stop::stop_active;
use crate::system::runs::RunOwner;

/// Gives the answers to the run of `epic`: typed into its live session, or by resuming its
/// saved session with them as the first message. The run is the one the epic has; none is made.
pub(super) fn deliver(state: &AppState, project: &ProjectId, epic: &str, group: &Group) -> Outcome {
    let Ok(epic_id) = epic.parse() else {
        return Outcome::Waiting;
    };
    let key = state
        .runtime
        .store
        .epic_runs_of(project.as_str())
        .ok()
        .and_then(|runs| runs.into_iter().find(|run| run.epic_id == epic))
        .map(|run| run.run_key);
    let Some(key) = key else {
        return Outcome::Waiting;
    };
    let owner = RunOwner::Epic(key);
    let run = match state
        .runtime
        .store
        .board_run_state_of(project.as_str(), &owner)
    {
        Ok(run) => run,
        Err(error) => return Outcome::Refused(error.to_string()),
    };
    match run.state {
        "queued" | "none" => return Outcome::Waiting,
        "running" => {
            let latest = group.answers.iter().map(|a| a.answered_at).max();
            if latest.is_some_and(|at| crate::clock::now() - at < RUNNING_GRACE) {
                return Outcome::Waiting;
            }
            let live = run
                .session
                .as_ref()
                .is_some_and(|session| state.runtime.live.is_live(session.work_id));
            if !live {
                // A session that cannot be typed into and still waits for its answer is
                // interrupted and resumed; one that went on keeps working.
                let files = FileStore::open(&state.shared);
                let waits = group.cards.iter().any(|id| {
                    files
                        .task(project, *id)
                        .is_ok_and(|task| task.agent_status == RunState::Paused)
                });
                if !waits {
                    return Outcome::Waiting;
                }
                if !stop_active(state, project, &owner) {
                    return Outcome::Refused(
                        "The run did not leave after it was interrupted; try again.".to_owned(),
                    );
                }
            }
        }
        _ => {}
    }
    let text = text_of(&group.answers);
    let ask = Ask {
        agent: None,
        note: None,
        answers: Some(&text),
        recovery: None,
    };
    match start(state, project, &epic_id, ask) {
        Ok(started) => {
            state.runtime.wake_worker();
            Outcome::Given {
                resumed: matches!(started, crate::server::runs::epic_start::Started::Run),
            }
        }
        Err(StartFail::Refused(reason)) => Outcome::Refused(reason),
        Err(StartFail::Cli(error)) => Outcome::Refused(error.to_string()),
        Err(StartFail::Runtime(error)) => Outcome::Refused(error.to_string()),
    }
}
