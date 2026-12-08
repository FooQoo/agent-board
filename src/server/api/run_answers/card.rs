//! Giving the answers to the run of a card.

use super::{Group, Outcome, RUNNING_GRACE, text_of};
use crate::business::decisions::record::DeliveryWay;
use crate::business::store::FileStore;
use crate::domain::{ProjectId, RunState};
use crate::server::AppState;
use crate::server::runs::log_notes::{self, LoggedNote};
use crate::server::runs::note_resume::{NoteRoute, plan, start_resume};
use crate::server::runs::resume_note::ResumeNote;
use crate::server::runs::stop::stop_active;
use crate::system::runs::RunOwner;

/// What a resumed run is told before its first message: the answers, and what to do with them.
/// It has no history line of its own: accepting the answers writes it (see `run_answers`).
pub(super) fn answers_note(text: &str) -> ResumeNote {
    ResumeNote {
        agent: format!(
            "## Answers to your questions\n\nThe person answered questions you asked. Check the card as it is now, then continue with these answers.\n\n{text}\n"
        ),
        english: String::new(),
        japanese: String::new(),
        replaces_fresh: false,
    }
}

/// The message typed into the live session of the card's run.
pub(super) fn live_message(task_id: i64, text: &str) -> String {
    format!(
        "The person answered questions you asked on card #{task_id}. Continue with these answers.\n\n{text}"
    )
}

/// Gives the answers to the run of card `task_id`: typed into its live session, or by resuming
/// its saved session with them as the first message.
pub(super) fn deliver(
    state: &AppState,
    project: &ProjectId,
    task_id: i64,
    group: &Group,
) -> Outcome {
    let owner = RunOwner::Card(task_id);
    let run = match state
        .runtime
        .store
        .board_run_state_of(project.as_str(), &owner)
    {
        Ok(run) => run,
        Err(error) => return Outcome::Refused(error.to_string()),
    };
    let text = text_of(&group.answers);
    match run.state {
        // A run that waits to start takes the answers once it runs.
        "queued" | "none" => return Outcome::Waiting,
        "running" => {
            let latest = group.answers.iter().map(|a| a.answered_at).max();
            if latest.is_some_and(|at| crate::clock::now() - at < RUNNING_GRACE) {
                return Outcome::Waiting;
            }
            let Some(session) = &run.session else {
                return Outcome::Waiting;
            };
            if state.runtime.live.is_live(session.work_id) {
                let message = live_message(task_id, &text);
                if let Err(error) = state.runtime.live.send_user(session.work_id, &message) {
                    return Outcome::Refused(error.to_string());
                }
                let note = LoggedNote {
                    text: &text,
                    id: None,
                };
                log_notes::record(state, session.work_id, &[note], DeliveryWay::Live);
                return Outcome::Given { resumed: false };
            }
            // A session that cannot be typed into and still waits for its answer is
            // interrupted and resumed; one that went on keeps working.
            let files = FileStore::open(&state.shared);
            let waits = files
                .task(project, task_id)
                .is_ok_and(|task| task.agent_status == RunState::Paused);
            if !waits {
                return Outcome::Waiting;
            }
            if !stop_active(state, project, &owner) {
                return Outcome::Refused(
                    "The run did not leave after it was interrupted; try again.".to_owned(),
                );
            }
        }
        _ => {}
    }
    resume(state, project, task_id, &text)
}

/// Starts the card's next run with the answers before its first message.
fn resume(state: &AppState, project: &ProjectId, task_id: i64, text: &str) -> Outcome {
    let files = FileStore::open(&state.shared);
    let plan = match plan(state, &files, project, task_id) {
        Ok(NoteRoute::Run(plan)) => plan,
        // The card is running, waits for its epic's run, has not run yet, or cannot start now.
        Ok(NoteRoute::Elsewhere | NoteRoute::Plan | NoteRoute::Held(_)) => return Outcome::Waiting,
        Err(refusal) => return Outcome::Refused(refusal.reason),
    };
    let note = answers_note(text);
    match start_resume(state, &files, project, task_id, plan, Some(&note)) {
        Ok(_) => {
            state.runtime.wake_worker();
            Outcome::Given { resumed: true }
        }
        Err(reason) => Outcome::Refused(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answers_come_before_the_first_message_with_no_history_line_of_their_own() {
        let note = answers_note("### Q-1: Which?\n\nChoice: A (`a`)");
        assert!(note.agent.starts_with("## Answers to your questions"));
        assert!(note.agent.contains("### Q-1: Which?"));
        assert!(note.english.is_empty() && note.japanese.is_empty());
        assert!(live_message(7, "x").contains("card #7"));
    }
}
