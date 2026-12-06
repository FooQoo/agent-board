//! An agent acknowledges a note: it has read the note sent to its card. The acknowledgement
//! closes the request and writes one history line on the card, in one batch.

use chrono::{DateTime, Utc};

use super::message_change;
use crate::business::decisions::record::{Message, RequestView, read_message};
use crate::business::store::FileStore;
use crate::business::store::model::HistoryRecord;
use crate::business::store::ops::save::save_changes;
use crate::business::store::ops::{lock_project, stamp};
use crate::business::store::reader;
use crate::domain::{Actor, Assignee, Column, ProjectId};
use crate::error::CliError;

impl FileStore {
    /// The agent that works the card acknowledges the note `id`, and the result says whether
    /// anything was written. Only an agent acknowledges, and only the card's current assignee:
    /// the write guard refuses any other session (`not_assignee`, `not_connected`), and a card
    /// that is not an AI card in Doing is refused (`task_is_done`, `task_archived`, or
    /// `invalid_value`). A withdrawn note is `request_withdrawn` and a request without a target
    /// is `invalid_value`. Acknowledging again changes nothing and adds no history line.
    pub fn acknowledge_note(
        &self,
        project: &ProjectId,
        id: &str,
        actor: Actor,
        now: DateTime<Utc>,
    ) -> Result<(RequestView, bool), CliError> {
        if actor != Actor::Ai {
            return Err(CliError::AiOnly {
                action: "acknowledging a note".into(),
            });
        }
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let Message::Request(mut request) = read_message(shared, &project_dir, id)? else {
            return Err(CliError::MessageTypeMismatch {
                id: id.to_owned(),
                expected: "request".into(),
            });
        };
        let Some(target) = request.target else {
            return Err(CliError::InvalidValue {
                field: "id".into(),
                reason: format!("{id} has no target card, so there is nothing to acknowledge."),
            });
        };
        if request.withdrawn_at.is_some() {
            return Err(CliError::RequestWithdrawn { id: id.to_owned() });
        }
        if request.delivery.acknowledged_at.is_some() {
            return Ok((RequestView::of(&request), false));
        }
        let mut task = reader::read_task_strict(shared, project, target)?;
        if task.archived_at.is_some() {
            return Err(CliError::TaskArchived { id: target });
        }
        if task.task_status == Column::Done {
            return Err(CliError::TaskIsDone { id: target });
        }
        if task.task_status != Column::Doing || task.assignee != Assignee::Ai {
            return Err(CliError::InvalidValue {
                field: "id".into(),
                reason: format!(
                    "Only an AI card in Doing takes an acknowledgement; #{target} is not."
                ),
            });
        }
        // Refuses, before anything is written, every session but the card's current assignee.
        crate::business::store::ops::assignment::ensure_session_may_write(
            shared,
            &project_dir,
            &task,
        )?;

        let at = stamp(now);
        request.delivery.delivered_at.get_or_insert(at);
        request.delivery.acknowledged_at = Some(at);
        request.accepted_at.get_or_insert(at);
        let title = crate::business::decisions::message::title_of(&request.body);
        let language = self.history_language(project, &task)?;
        task.history.push(HistoryRecord {
            at,
            by: crate::business::store::writer::by(),
            reason: language
                .text(
                    &format!("Acknowledged the note {id}: {title}"),
                    &format!("ノート {id} を確認しました: {title}"),
                )
                .to_owned(),
        });
        task.updated_at = at;
        let text = reader::read_body(shared, project, target)?;
        let mut changes = vec![message_change(
            &project_dir,
            &Message::Request(request.clone()),
            false,
        )?];
        changes.extend(crate::business::store::ops::save::task_pair_changes(
            shared,
            &project_dir,
            &task,
            Some(&text),
        )?);
        save_changes(&project_dir, changes)?;
        Ok((RequestView::of(&request), true))
    }
}
