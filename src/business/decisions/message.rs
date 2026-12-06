//! Questions and requests in one shape.
//!
//! Lists, the band and notifications read only [`Message`]. What differs between the two
//! kinds stays inside their types; both come from a message file.

use serde::{Deserialize, Serialize};

use crate::business::decisions::record::{
    PlanState, PlanView, QuestionStatus, QuestionView, RequestStatus, RequestView,
};
use crate::business::store::reader::ProjectSnapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageKind {
    Question,
    Request,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Party {
    Ai,
    Human,
}

/// One item of the common shape. `turn` is who has to act; `None` means it is over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: MessageKind,
    pub from: Party,
    pub to: Party,
    pub turn: Option<Party>,
    /// The first line of a message.
    pub title: String,
    pub created_at: String,
    pub tasks: Vec<i64>,
    pub epic_id: Option<String>,
    /// The planning of a request that names no card; absent for everything else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<PlanView>,
    /// A question that needs no answer: the work goes on. Absent for everything else.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub notice: bool,
    /// The request whose planning session asked this question. Absent for everything else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
}

/// What the two kinds have in common.
pub trait MessageSource {
    fn message(&self) -> Message;
}

/// The first non-empty line of a text as plain text, up to 200 characters: Markdown marks are removed.
pub fn title_of(body: &str) -> String {
    crate::foundation::text::first_line_plain(body)
        .chars()
        .take(200)
        .collect()
}

pub struct Question<'a>(pub &'a QuestionView);
pub struct Request<'a>(pub &'a RequestView);

impl MessageSource for Question<'_> {
    fn message(&self) -> Message {
        let q = self.0;
        Message {
            id: q.id.clone(),
            kind: MessageKind::Question,
            from: Party::Ai,
            to: Party::Human,
            // An answer stays listed as the agent's turn until an agent accepts it.
            turn: match q.status {
                QuestionStatus::Open => Some(Party::Human),
                QuestionStatus::Answered
                    if q.reply.as_ref().is_some_and(|r| r.accepted_at.is_none()) =>
                {
                    Some(Party::Ai)
                }
                _ => None,
            },
            title: title_of(&q.body),
            created_at: crate::clock::format_utc(q.created_at),
            tasks: q.tasks.clone(),
            epic_id: None,
            plan: None,
            notice: q.notice,
            request_id: q.request_id.clone(),
        }
    }
}

impl MessageSource for Request<'_> {
    fn message(&self) -> Message {
        let r = self.0;
        Message {
            id: r.id.clone(),
            kind: MessageKind::Request,
            from: Party::Human,
            to: Party::Ai,
            turn: match (&r.plan, r.status) {
                (Some(plan), RequestStatus::Accepted) => match plan.state {
                    PlanState::Planning => Some(Party::Ai),
                    // The plan goes on once the person answers the questions it left.
                    PlanState::Awaiting => Some(Party::Human),
                    // Over: the person looks at the outcome, until it is no longer listed.
                    PlanState::Done | PlanState::Failed => r
                        .plan
                        .as_ref()
                        .is_some_and(|p| p.listed(crate::clock::now()))
                        .then_some(Party::Human),
                },
                (_, status) => (status == RequestStatus::Open).then_some(Party::Ai),
            },
            title: title_of(&r.body),
            created_at: crate::clock::format_utc(r.created_at),
            tasks: Vec::new(),
            epic_id: None,
            plan: r.plan.clone(),
            notice: false,
            request_id: None,
        }
    }
}

/// The open messages of a project, oldest first (ties by ID). Accepted and withdrawn messages
/// are left out: nothing is waiting on them, and no screen lists them. An answer no agent
/// accepted yet stays, as the agent's turn.
pub fn messages(snapshot: &ProjectSnapshot) -> Vec<Message> {
    let now = crate::clock::now();
    let mut all: Vec<Message> = snapshot
        .questions
        .iter()
        .filter(|q| !q.hidden(now))
        .map(|q| Question(q).message())
        .chain(snapshot.requests.iter().map(|r| Request(r).message()))
        .filter(|e| e.turn.is_some())
        .collect();
    all.sort_by(|a, b| (&a.created_at, &a.id).cmp(&(&b.created_at, &b.id)));
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business::decisions::record::{PlanFailure, RequestView};

    fn request(state: PlanState, ended: bool) -> RequestView {
        let at = crate::clock::now();
        RequestView {
            id: "Q-1".into(),
            kind: "request",
            from: "human",
            to: "ai",
            body: "Plan the export.".into(),
            status: RequestStatus::Accepted,
            target_task_id: None,
            delivery: None,
            plan: Some(PlanView {
                state,
                ended_at: ended.then_some(at),
                cards: Vec::new(),
                epic_id: None,
                failure: (state == PlanState::Failed).then_some(PlanFailure::Empty),
            }),
            agent_id: None,
            accepted_at: Some(at),
            withdrawn_at: None,
            created_at: at,
        }
    }

    #[test]
    fn a_plan_that_waits_for_answers_is_the_persons_turn_and_stays_listed() {
        let waiting = request(PlanState::Awaiting, true);
        assert_eq!(Request(&waiting).message().turn, Some(Party::Human));
        let later = crate::clock::now() + chrono::Duration::days(30);
        assert!(waiting.plan.as_ref().unwrap().listed(later));
        let planning = request(PlanState::Planning, false);
        assert_eq!(Request(&planning).message().turn, Some(Party::Ai));
        let failed = request(PlanState::Failed, true);
        assert!(!failed.plan.as_ref().unwrap().listed(later));
    }
}
