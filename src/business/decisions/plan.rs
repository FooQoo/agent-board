//! Recording the planning of a request that names no card: the board starts it together with
//! the acceptance, and ends it when the planning session ends. The request stays in the
//! Messages list because of this record.

use chrono::{DateTime, Utc};

use super::message_change;
use crate::business::decisions::record::{
    Message, MessageState, Plan, PlanState, RequestView, read_message,
};
use crate::business::store::FileStore;
use crate::business::store::ops::save::save_changes;
use crate::business::store::ops::{lock_project, stamp};
use crate::domain::{Actor, ProjectId};
use crate::error::CliError;

fn not_a_request(id: &str) -> CliError {
    CliError::InvalidValue {
        field: "id".into(),
        reason: format!("{id} is a question, not a request."),
    }
}

impl FileStore {
    /// Accept the open request `id` for the planning session the board starts, and record that
    /// it is planning. The first acceptance is final, like [`FileStore::accept_message`].
    pub fn accept_request_for_plan(
        &self,
        project: &ProjectId,
        id: &str,
        actor: Actor,
        now: DateTime<Utc>,
    ) -> Result<RequestView, CliError> {
        if actor != Actor::Ai {
            return Err(CliError::AiOnly {
                action: "accepting a message".into(),
            });
        }
        let (project_dir, _lock) = lock_project(self.shared_dir(), project)?;
        let Message::Request(mut request) = read_message(self.shared_dir(), &project_dir, id)?
        else {
            return Err(not_a_request(id));
        };
        match request.state() {
            MessageState::Withdrawn => {
                return Err(CliError::RequestWithdrawn { id: id.to_owned() });
            }
            MessageState::Closed => return Err(CliError::RequestAccepted { id: id.to_owned() }),
            MessageState::Open | MessageState::Held => {}
        }
        if request.target.is_some() {
            return Err(CliError::InvalidValue {
                field: "id".into(),
                reason: format!("{id} is a note for a card and is not planned."),
            });
        }
        request.accepted_at = Some(stamp(now));
        request.plan = Some(Plan::started());
        let message = Message::Request(request.clone());
        save_changes(
            &project_dir,
            vec![message_change(&project_dir, &message, false)?],
        )?;
        Ok(RequestView::of(&request))
    }

    /// Put the planning of the request `id` back to planning, because its run is continued
    /// (resumed, or started again with the earlier runs' log). The cards the earlier run made
    /// stay; the end of the new run records the plan as it turns out then. A request that is
    /// planning already is returned as it is, and one that never started a plan is refused.
    pub fn restart_request_plan(
        &self,
        project: &ProjectId,
        id: &str,
    ) -> Result<RequestView, CliError> {
        let (project_dir, _lock) = lock_project(self.shared_dir(), project)?;
        let Message::Request(mut request) = read_message(self.shared_dir(), &project_dir, id)?
        else {
            return Err(not_a_request(id));
        };
        match &request.plan {
            None => {
                return Err(CliError::InvalidValue {
                    field: "id".into(),
                    reason: format!("{id} has not started a plan."),
                });
            }
            Some(plan) if plan.state == PlanState::Planning => {
                return Ok(RequestView::of(&request));
            }
            Some(_) => {}
        }
        request.plan = Some(Plan::started());
        let message = Message::Request(request.clone());
        save_changes(
            &project_dir,
            vec![message_change(&project_dir, &message, false)?],
        )?;
        Ok(RequestView::of(&request))
    }

    /// Record how the planning of the request `id` ended: `ended` is the plan as it turned out
    /// (not [`PlanState::Planning`]). A request that is not planning is returned as it is, so
    /// the end is recorded once.
    pub fn end_request_plan(
        &self,
        project: &ProjectId,
        id: &str,
        ended: Plan,
    ) -> Result<RequestView, CliError> {
        debug_assert!(ended.state != PlanState::Planning);
        let (project_dir, _lock) = lock_project(self.shared_dir(), project)?;
        let Message::Request(mut request) = read_message(self.shared_dir(), &project_dir, id)?
        else {
            return Err(not_a_request(id));
        };
        if request
            .plan
            .as_ref()
            .is_some_and(|plan| plan.state == PlanState::Planning)
        {
            request.plan = Some(Plan {
                ended_at: ended.ended_at.map(stamp),
                ..ended
            });
            let message = Message::Request(request.clone());
            save_changes(
                &project_dir,
                vec![message_change(&project_dir, &message, false)?],
            )?;
        }
        Ok(RequestView::of(&request))
    }
}
