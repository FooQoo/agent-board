//! The planning of a request that names no card: the request stays in the Messages list while a
//! planning session works on it, and keeps its outcome (the cards the plan made, or why it made
//! none) for a while after the session ends.
//!
//! The record is stored in the request's frontmatter under `plan`. The board writes it when it
//! starts the planning session and again when the session ends; nothing else changes it.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use super::model::Request;
use crate::business::store::validate::Defect;

/// How long the outcome of a plan that made its cards stays listed after the session ended.
pub const DONE_LISTED_HOURS: i64 = 24;
/// How long a failed plan stays listed, so the person can send the request again.
pub const FAILED_LISTED_HOURS: i64 = 72;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlanState {
    /// The planning session is queued or running.
    Planning,
    /// The session ended without making a card and left questions of the request open: the
    /// plan goes on once they are answered.
    Awaiting,
    /// The session ended and the plan made its cards.
    Done,
    /// The session failed, was stopped, or ended without making a card.
    Failed,
}

/// Why a plan made no card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlanFailure {
    /// The session exited with an error, or its exit was not recorded.
    Error,
    /// A person stopped the session, or its work item was canceled.
    Stopped,
    /// The session ended well but registered no card.
    Empty,
}

/// What is stored about the planning of a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub state: PlanState,
    /// When the session ended; `None` while it is planning.
    pub ended_at: Option<DateTime<Utc>>,
    /// The cards the plan made, in number order.
    pub cards: Vec<i64>,
    /// The epic the plan made, when it made one.
    pub epic_id: Option<String>,
    /// Why a failed plan made no card.
    pub failure: Option<PlanFailure>,
}

impl Plan {
    pub fn started() -> Self {
        Plan {
            state: PlanState::Planning,
            ended_at: None,
            cards: Vec::new(),
            epic_id: None,
            failure: None,
        }
    }
}

/// The plan of a request as callers receive it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PlanView {
    pub state: PlanState,
    #[serde(with = "crate::clock::serde_opt_utc")]
    pub ended_at: Option<DateTime<Utc>>,
    pub cards: Vec<i64>,
    pub epic_id: Option<String>,
    pub failure: Option<PlanFailure>,
}

impl PlanView {
    /// Whether the request is still listed at `now`: always while planning or waiting for
    /// answers, and for a while after the plan is over.
    pub fn listed(&self, now: DateTime<Utc>) -> bool {
        let hours = match self.state {
            PlanState::Planning | PlanState::Awaiting => return true,
            PlanState::Done => DONE_LISTED_HOURS,
            PlanState::Failed => FAILED_LISTED_HOURS,
        };
        self.ended_at
            .is_none_or(|end| now < end + Duration::hours(hours))
    }

    pub fn of(request: &Request) -> Option<Self> {
        let plan = request.plan.as_ref()?;
        Some(PlanView {
            state: plan.state,
            ended_at: plan.ended_at,
            cards: plan.cards.clone(),
            epic_id: plan.epic_id.clone(),
            failure: plan.failure,
        })
    }
}

/// The defects of a request's plan.
pub(super) fn plan_defect(request: &Request) -> Option<Defect> {
    let plan = request.plan.as_ref()?;
    let defect = |reason: &str| {
        Some(Defect {
            field: "plan".into(),
            reason: reason.into(),
        })
    };
    if request.target.is_some() {
        return defect("Only a request with no target card is planned.");
    }
    if request.accepted_at.is_none() {
        return defect("A request is accepted when its planning starts.");
    }
    match plan.state {
        PlanState::Planning if plan.ended_at.is_some() => {
            defect("A plan that is going on has not ended.")
        }
        PlanState::Awaiting | PlanState::Done | PlanState::Failed if plan.ended_at.is_none() => {
            defect("A plan whose session ended has an end time.")
        }
        PlanState::Awaiting if plan.failure.is_some() => {
            defect("A plan that waits for answers has not failed.")
        }
        PlanState::Done if plan.cards.is_empty() && plan.epic_id.is_none() => {
            defect("A plan that is done made a card or an epic.")
        }
        _ => None,
    }
}

/// The stored form of a plan: the `plan` mapping of the request's frontmatter.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct PlanFront {
    state: PlanState,
    #[serde(
        default,
        with = "crate::clock::serde_opt_utc",
        skip_serializing_if = "Option::is_none"
    )]
    ended_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    cards: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    epic: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    failure: Option<PlanFailure>,
}

impl From<PlanFront> for Plan {
    fn from(front: PlanFront) -> Self {
        Plan {
            state: front.state,
            ended_at: front.ended_at,
            cards: front.cards,
            epic_id: front.epic,
            failure: front.failure,
        }
    }
}

impl From<&Plan> for PlanFront {
    fn from(plan: &Plan) -> Self {
        PlanFront {
            state: plan.state,
            ended_at: plan.ended_at,
            cards: plan.cards.clone(),
            epic: plan.epic_id.clone(),
            failure: plan.failure,
        }
    }
}
