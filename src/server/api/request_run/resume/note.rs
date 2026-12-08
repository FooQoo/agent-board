//! What a person gives a plan that continues, and how it reaches the session and the log.

use crate::business::decisions::record::DeliveryWay;
use crate::server::AppState;
use crate::server::runs::log_notes::{self, LoggedNote};

/// What the person gives a plan that continues.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Note<'a> {
    /// A note the person wrote for the plan.
    Person(&'a str),
    /// The answers to questions the planning session asked, as [`super::super::plan_answers`]
    /// writes them.
    Answers(&'a str),
}

impl Note<'_> {
    /// The message typed into a live session.
    pub(super) fn live(self, request_id: &str, project: &str) -> String {
        match self {
            Note::Person(text) => format!(
                "The person sent a note for the plan of request {request_id}. Follow it as you continue.\n\n{text}"
            ),
            Note::Answers(text) => format!(
                "The person answered questions you asked for the plan of request {request_id}. Check what is on the board already (`agboard --project \"{project}\" epic ls` and `agboard --project \"{project}\" ls`), then continue the plan with these answers.\n\n{text}"
            ),
        }
    }
}

impl Note<'_> {
    /// Writes a person's note into the log of the run `work_id`, so the plan's log shows it.
    /// Answers are not a note: the question they answer shows them.
    pub(super) fn record(self, state: &AppState, work_id: i64, way: DeliveryWay) {
        if let Note::Person(text) = self {
            let note = LoggedNote { text, id: None };
            log_notes::record(state, work_id, &[note], way);
        }
    }
}
