//! The note of a request: a request sent to one card lands in that card's inbox.
//!
//! The target and the delivery are stored in the request's frontmatter. The state is never
//! stored; it is derived from the timestamps: no delivery time is `pending`, a delivery time
//! without an acknowledgement is `delivered`, and an acknowledgement is `acknowledged`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::model::Request;
use crate::file_store::validate::Defect;

/// How a note reached the agent that works the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeliveryWay {
    /// Typed into the running session.
    Live,
    /// Handed over when a stopped session was resumed.
    Resume,
    /// Handed over by the agent's hook at its next step.
    Hook,
    /// Added to the first instruction when the card started.
    Brief,
}

impl DeliveryWay {
    pub fn as_str(self) -> &'static str {
        match self {
            DeliveryWay::Live => "live",
            DeliveryWay::Resume => "resume",
            DeliveryWay::Hook => "hook",
            DeliveryWay::Brief => "brief",
        }
    }
}

/// Where a note is on its way to the agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NoteState {
    Pending,
    Delivered,
    Acknowledged,
}

impl NoteState {
    pub fn as_str(self) -> &'static str {
        match self {
            NoteState::Pending => "pending",
            NoteState::Delivered => "delivered",
            NoteState::Acknowledged => "acknowledged",
        }
    }
}

/// What is stored about the delivery of a note. Each time is written once and never cleared.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Delivery {
    /// `None` when the way was not recorded, for example a note acknowledged before any
    /// delivery was recorded.
    pub way: Option<DeliveryWay>,
    pub delivered_at: Option<DateTime<Utc>>,
    pub acknowledged_at: Option<DateTime<Utc>>,
}

impl Delivery {
    pub fn state(&self) -> NoteState {
        if self.acknowledged_at.is_some() {
            NoteState::Acknowledged
        } else if self.delivered_at.is_some() {
            NoteState::Delivered
        } else {
            NoteState::Pending
        }
    }
}

/// The delivery of a note as callers receive it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryView {
    pub state: NoteState,
    /// How the note reached the agent; `null` until it was delivered, or when not recorded.
    pub way: Option<DeliveryWay>,
    #[serde(with = "crate::clock::serde_opt_utc")]
    pub delivered_at: Option<DateTime<Utc>>,
    #[serde(with = "crate::clock::serde_opt_utc")]
    pub acknowledged_at: Option<DateTime<Utc>>,
}

impl DeliveryView {
    /// The delivery of a request, or `None` when it has no target card.
    pub fn of(request: &Request) -> Option<Self> {
        request.target?;
        let d = &request.delivery;
        Some(DeliveryView {
            state: d.state(),
            way: d.way,
            delivered_at: d.delivered_at,
            acknowledged_at: d.acknowledged_at,
        })
    }
}

impl Request {
    /// The state of this request as a note, or `None` when it has no target card.
    pub fn note_state(&self) -> Option<NoteState> {
        self.target.map(|_| self.delivery.state())
    }
}

fn defect(field: &str, reason: &str) -> Defect {
    Defect {
        field: field.into(),
        reason: reason.into(),
    }
}

/// The defects of a request's target and delivery fields.
pub(super) fn note_defect(request: &Request) -> Option<Defect> {
    let d = &request.delivery;
    match request.target {
        Some(id) if id < 1 => Some(defect("target", "The target is a positive task number.")),
        None if *d != Delivery::default() => Some(defect(
            "delivery",
            "Only a request with a target has a delivery.",
        )),
        _ if d.way.is_some() && d.delivered_at.is_none() => {
            Some(defect("deliveryWay", "A way needs a delivery time."))
        }
        _ if d.acknowledged_at.is_some() && d.delivered_at.is_none() => Some(defect(
            "acknowledgedAt",
            "An acknowledged note was delivered.",
        )),
        _ if matches!((d.delivered_at, d.acknowledged_at), (Some(a), Some(b)) if b < a) => {
            Some(defect(
                "acknowledgedAt",
                "A note is acknowledged after it is delivered.",
            ))
        }
        _ => None,
    }
}

/// The notes in a card's inbox, oldest first: the requests whose target is `task_id`, without
/// the withdrawn ones. All of them are kept, whatever their state.
pub fn notes_of(
    requests: &[super::view::RequestView],
    task_id: i64,
) -> Vec<super::view::RequestView> {
    let mut notes: Vec<_> = requests
        .iter()
        .filter(|r| {
            r.target_task_id == Some(task_id) && r.status != super::view::RequestStatus::Withdrawn
        })
        .cloned()
        .collect();
    notes.sort_by_key(|r| (r.created_at, r.number()));
    notes
}
