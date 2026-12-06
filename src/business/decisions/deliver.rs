//! Recording that a note reached the agent. The first delivery is final: its time and way
//! are kept, and a later one changes nothing.

use chrono::{DateTime, Utc};

use super::message_change;
use crate::business::decisions::record::{DeliveryWay, Message, RequestView, read_message};
use crate::business::store::FileStore;
use crate::business::store::ops::save::save_changes;
use crate::business::store::ops::{lock_project, stamp};
use crate::domain::ProjectId;
use crate::error::CliError;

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
    ) -> Result<RequestView, CliError> {
        let (project_dir, _lock) = lock_project(self.shared_dir(), project)?;
        let Message::Request(mut request) = read_message(self.shared_dir(), &project_dir, id)?
        else {
            return Err(CliError::InvalidValue {
                field: "id".into(),
                reason: format!("{id} is a question, not a note."),
            });
        };
        if request.target.is_none() {
            return Err(CliError::InvalidValue {
                field: "id".into(),
                reason: format!("{id} has no target card."),
            });
        }
        if request.withdrawn_at.is_some() {
            return Err(CliError::RequestWithdrawn { id: id.to_owned() });
        }
        if request.delivery.delivered_at.is_none() {
            request.delivery.delivered_at = Some(stamp(now));
            request.delivery.way = Some(way);
            let change = message_change(&project_dir, &Message::Request(request.clone()), false)?;
            save_changes(&project_dir, vec![change])?;
        }
        Ok(RequestView::of(&request))
    }
}
