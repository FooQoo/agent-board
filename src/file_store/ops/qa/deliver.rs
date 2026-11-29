//! Recording that a note reached the agent. The first delivery is final: its time and way
//! are kept, and a later one changes nothing.

use chrono::{DateTime, Utc};

use super::super::{lock_project, stamp};
use super::message_change;
use crate::domain::ProjectId;
use crate::error::AgpjError;
use crate::file_store::FileStore;
use crate::file_store::qa::{DeliveryWay, Message, RequestView, read_message};
use crate::file_store::transaction::save_batch_locked;

impl FileStore {
    /// Record that the note `id` was delivered the given way. A request with no target is
    /// `invalid_value`; a withdrawn note is `request_withdrawn`. A note that was already
    /// delivered is returned as it is.
    pub fn mark_note_delivered(
        &self,
        project: &ProjectId,
        id: &str,
        way: DeliveryWay,
        now: DateTime<Utc>,
    ) -> Result<RequestView, AgpjError> {
        let (project_dir, _lock) = lock_project(self.shared_dir(), project)?;
        let Message::Request(mut request) = read_message(self.shared_dir(), &project_dir, id)?
        else {
            return Err(AgpjError::InvalidValue {
                field: "id".into(),
                reason: format!("{id} is a question, not a note."),
            });
        };
        if request.target.is_none() {
            return Err(AgpjError::InvalidValue {
                field: "id".into(),
                reason: format!("{id} has no target card."),
            });
        }
        if request.withdrawn_at.is_some() {
            return Err(AgpjError::RequestWithdrawn { id: id.to_owned() });
        }
        if request.delivery.delivered_at.is_none() {
            request.delivery.delivered_at = Some(stamp(now));
            request.delivery.way = Some(way);
            let change = message_change(&project_dir, &Message::Request(request.clone()), false)?;
            save_batch_locked(&project_dir, vec![change])?;
        }
        Ok(RequestView::of(&request))
    }
}
