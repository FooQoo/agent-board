//! Keeping the list of periodic summaries to its newest ten.

use super::{MAX_LISTED, Summary, io, layout, project_dir_checked, rows};
use crate::business::store::FileStore;
use crate::business::store::lock::WriteLock;
use crate::domain::ProjectId;
use crate::error::CliError;

impl FileStore {
    /// The summaries the list shows: not dismissed, newest first, at most [`MAX_LISTED`], even
    /// when hand-written lines or older data hold more.
    pub fn listed_summaries(&self, project: &ProjectId) -> Result<Vec<Summary>, CliError> {
        let mut found = self.summaries(project)?;
        found.retain(|s| !s.dismissed);
        found.truncate(MAX_LISTED);
        Ok(found)
    }

    /// Take stock: dismiss every summary beyond the newest [`MAX_LISTED`] that are not dismissed.
    /// Like [`Self::dismiss_summary`], it only sets `dismissed` on those summaries, under the
    /// project's write lock and in one transaction, so none is removed and summaries that cannot
    /// be read stay as they are. Returns how many summaries it dismissed.
    pub fn take_stock_of_summaries(&self, project: &ProjectId) -> Result<usize, CliError> {
        let project_dir = project_dir_checked(&self.shared, project)?;
        let _lock = WriteLock::acquire(&layout::write_lock(&project_dir))?;
        let mut live: Vec<Summary> = rows::all(&self.shared, project.as_str())?
            .iter()
            .filter_map(|doc| serde_json::from_str::<Summary>(doc).ok())
            .filter(|s| !s.dismissed)
            .collect();
        live.sort_by(|a, b| (b.to, &b.id).cmp(&(a.to, &a.id)));
        let excess: Vec<String> = live.into_iter().skip(MAX_LISTED).map(|s| s.id).collect();
        if excess.is_empty() {
            return Ok(0);
        }
        rows::write(&self.shared, project.as_str(), |tx| {
            for id in &excess {
                let Some(doc) = rows::read(tx, project.as_str(), id)? else {
                    continue;
                };
                let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&doc) else {
                    continue;
                };
                value["dismissed"] = serde_json::Value::Bool(true);
                let text = serde_json::to_string(&value)
                    .map_err(|e| io::write_error(&format!("summaries/{id}"), e))?;
                rows::put(tx, project.as_str(), id, &text)?;
            }
            Ok(((), true))
        })?;
        Ok(excess.len())
    }
}
