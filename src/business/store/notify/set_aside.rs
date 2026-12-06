//! Questions and requests a person set aside from the lists of the Messages screen.
//!
//! The IDs live in `notify/messages-set-aside.json`, next to the summaries, as `{"ids": [...]}`.
//! Setting a message aside only adds its ID there: the message file is never touched, and every
//! history line and card reference stays as it was. An answer an agent has not taken in yet can
//! be set aside too; the answer still reaches the agent, because nothing about the question
//! changes. A question that waits for an answer cannot be set aside: it needs an answer first. A
//! request can be set aside whatever became of it, once it is no longer open: the server withdraws
//! an open one and stops a plan that is going on before it sets the request aside (see
//! `server::api::messages::set_aside`).

use std::collections::HashSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::{NOTIFY_DIR, io, layout, project_dir_checked};
use crate::business::decisions::message::{
    Message, MessageKind, MessageSource, Party, Question, Request,
};
use crate::business::decisions::record::{MessageView, RequestStatus};
use crate::business::store::FileStore;
use crate::business::store::lock::WriteLock;
use crate::domain::ProjectId;
use crate::error::CliError;

const FILE: &str = "messages-set-aside.json";

#[derive(Debug, Default, Serialize, Deserialize)]
struct Record {
    #[serde(default)]
    ids: Vec<String>,
}

/// The place after which the next page of finished messages starts: the last row's number and ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettledPlace {
    pub number: i64,
    pub id: String,
}

impl SettledPlace {
    /// Whether a row sorts after this place in the newest-first order.
    pub fn precedes(&self, number: i64, id: &str) -> bool {
        (number, id) < (self.number, self.id.as_str())
    }
}

/// The message in the common shape.
fn shape(view: &MessageView) -> Message {
    match view {
        MessageView::Question(q) => Question(q).message(),
        MessageView::Request(r) => Request(r).message(),
    }
}

/// Whether the message may be set aside. A question: it is over, or it is an answer no agent
/// took in yet. A request: it is not open, so it was accepted (a plan that is going on included;
/// the caller stops it first) or withdrawn.
fn can_set_aside(view: &MessageView, message: &Message) -> bool {
    match view {
        MessageView::Request(r) => r.status != RequestStatus::Open,
        MessageView::Question(_) => {
            message.turn.is_none() || (message.from == Party::Ai && message.turn == Some(Party::Ai))
        }
    }
}

impl FileStore {
    fn set_aside_path(&self, project: &ProjectId) -> Result<PathBuf, CliError> {
        Ok(project_dir_checked(&self.shared, project)?
            .join(NOTIFY_DIR)
            .join(FILE))
    }

    /// The IDs set aside. A file that cannot be read counts as empty: the lists then show
    /// everything again, which loses nothing.
    pub fn set_aside_ids(&self, project: &ProjectId) -> Result<Vec<String>, CliError> {
        let path = self.set_aside_path(project)?;
        if !path.is_file() {
            return Ok(Vec::new());
        }
        let Ok(text) = io::read_text(&path, &layout::shared_label(&self.shared, &path)) else {
            return Ok(Vec::new());
        };
        Ok(serde_json::from_str::<Record>(&text)
            .map(|record| record.ids)
            .unwrap_or_default())
    }

    /// The messages that are over, newest first (by number, then ID), without the ones set aside:
    /// `limit` of them after the place `after` names, and the place of the last one when more
    /// follow. The place is a keyset, not an offset, so a message that finishes or is set aside
    /// between two reads never makes a page skip or repeat one. `kind` keeps one kind of message.
    /// A question held back or hidden is never listed.
    pub fn settled_messages(
        &self,
        project: &ProjectId,
        kind: Option<MessageKind>,
        limit: usize,
        after: Option<&SettledPlace>,
    ) -> Result<(Vec<Message>, Option<SettledPlace>), CliError> {
        let aside: HashSet<String> = self.set_aside_ids(project)?.into_iter().collect();
        let now = crate::clock::now();
        let mut over: Vec<(i64, Message)> = self
            .messages(project)?
            .iter()
            .filter(|view| match view {
                MessageView::Question(q) => !q.hidden(now) && view.state() != "held",
                MessageView::Request(_) => true,
            })
            .map(|view| (view.number(), shape(view)))
            .filter(|(number, message)| {
                message.turn.is_none()
                    && !aside.contains(&message.id)
                    && kind.is_none_or(|k| k == message.kind)
                    && after.is_none_or(|place| place.precedes(*number, &message.id))
            })
            .collect();
        over.sort_by(|(a, a_message), (b, b_message)| {
            b.cmp(a).then_with(|| b_message.id.cmp(&a_message.id))
        });
        let more = over.len() > limit;
        over.truncate(limit);
        let next = match (more, over.last()) {
            (true, Some((number, message))) => Some(SettledPlace {
                number: *number,
                id: message.id.clone(),
            }),
            _ => None,
        };
        Ok((over.into_iter().map(|(_, message)| message).collect(), next))
    }

    /// Sets one message aside. Doing it again changes nothing. The message file stays as it is.
    pub fn set_aside_message(&self, project: &ProjectId, id: &str) -> Result<Message, CliError> {
        let project_dir = project_dir_checked(&self.shared, project)?;
        // Read first: the read takes the project's lock itself.
        let view = self.message(project, id)?;
        let message = shape(&view);
        if !can_set_aside(&view, &message) {
            return Err(CliError::MessageStillOpen { id: id.to_owned() });
        }
        let _lock = WriteLock::acquire(&layout::write_lock(&project_dir))?;
        let mut ids = self.set_aside_ids(project)?;
        if !ids.iter().any(|known| known == id) {
            ids.push(id.to_owned());
            let path = self.set_aside_path(project)?;
            let label = layout::shared_label(&self.shared, &path);
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| io::write_error(&label, e))?;
            }
            let text =
                serde_json::to_string(&Record { ids }).map_err(|e| io::write_error(&label, e))?;
            io::write_atomic(&path, text.as_bytes(), &label)?;
        }
        Ok(message)
    }
}
