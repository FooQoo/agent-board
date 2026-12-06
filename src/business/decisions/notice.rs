//! Notices that nobody answered: the board closes them by itself after a while.

use chrono::{DateTime, Utc};

use super::message_change;
use crate::business::decisions::record::{Message, QaIndex};
use crate::business::store::FileStore;
use crate::business::store::ops::save::save_changes;
use crate::business::store::ops::{lock_project, stamp};
use crate::domain::ProjectId;
use crate::error::CliError;

impl FileStore {
    /// Withdraw the open notices older than `NOTICE_LIFETIME_DAYS` that have no reply. A
    /// withdrawn notice is no longer listed and needs nothing from anyone. Returns their IDs.
    pub fn close_expired_notices(
        &self,
        project: &ProjectId,
        now: DateTime<Utc>,
    ) -> Result<Vec<String>, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let at = stamp(now);
        let index = QaIndex::load(shared, &project_dir)?;
        let mut changes = Vec::new();
        let mut ids = Vec::new();
        for question in index.questions().filter(|q| q.notice_expired(at)) {
            let mut closed = question.clone();
            closed.withdrawn_at = Some(at);
            changes.push(message_change(
                &project_dir,
                &Message::Question(closed),
                false,
            )?);
            ids.push(question.id.clone());
        }
        if !changes.is_empty() {
            save_changes(&project_dir, changes)?;
        }
        Ok(ids)
    }
}
