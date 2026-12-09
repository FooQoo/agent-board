//! The periodic summaries of a project.
//!
//! Each summary is one row of the database (see `rows`). A summary names the results recorded in
//! one window; the server writes it mechanically, with no model involved. A window with no results
//! writes nothing.
//!
//! The summaries are a permanent record: none is ever removed. A summary the user has dealt with
//! carries `dismissed: true` and stays. Every change takes the project's write lock and changes
//! only the summaries it is about, in one transaction. A stored summary this build cannot read is
//! kept as it is and never listed.

use chrono::{DateTime, Timelike, Utc};
use serde::{Deserialize, Serialize};

use super::FileStore;
use super::io;
use super::layout;
use super::lock::WriteLock;
use super::model::TaskView;
use super::projection::{ChangeSet, Facet, Resource, ResourceChange, ResourceId};
use super::reader::project_dir_checked;
use crate::domain::ProjectId;
use crate::error::CliError;

/// How many summaries stay listed. Writing a summary dismisses the ones beyond this many, and the
/// list never returns more.
pub const MAX_LISTED: usize = 10;

/// One result a summary reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryResult {
    pub task_id: i64,
    /// The version of the result in the task's results, so a client can open that result. A line
    /// written before this field existed has none and links to the task's results as a whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    pub title: String,
    #[serde(with = "crate::clock::serde_utc")]
    pub at: DateTime<Utc>,
}

/// The results of one window of one project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// Derived from the end of the window (`s-20261120T093000Z`), so writing a window twice
    /// writes it once.
    pub id: String,
    /// Set when the user dismisses the summary; it stays in the file.
    #[serde(default)]
    pub dismissed: bool,
    #[serde(with = "crate::clock::serde_utc")]
    pub from: DateTime<Utc>,
    #[serde(with = "crate::clock::serde_utc")]
    pub to: DateTime<Utc>,
    pub results: Vec<SummaryResult>,
}

impl Summary {
    /// The summary of the results recorded after `from` and up to `to` across `tasks`, or `None`
    /// when there are none. Archived cards, drafts, and the guide's sample card are not reported.
    pub fn for_window(
        tasks: &[TaskView],
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Option<Summary> {
        let to = to.with_nanosecond(0).unwrap_or(to);
        let mut results: Vec<SummaryResult> = tasks
            .iter()
            .filter(|t| {
                t.archived_at.is_none() && t.draft.is_none() && t.onboarding_sample.is_none()
            })
            .flat_map(|t| {
                t.results
                    .iter()
                    .filter(|r| r.at > from && r.at <= to)
                    .map(|r| SummaryResult {
                        task_id: t.id,
                        version: Some(r.version),
                        title: r.title.clone(),
                        at: r.at,
                    })
            })
            .collect();
        if results.is_empty() {
            return None;
        }
        results.sort_by_key(|r| (r.at, r.task_id));
        Some(Summary {
            id: format!("s-{}", to.format("%Y%m%dT%H%M%SZ")),
            dismissed: false,
            from,
            to,
            results,
        })
    }
}

/// The change a write of the summaries announces: the messages summary changed, so a client
/// reads the list of summaries again.
pub fn summaries_changed(id: &ProjectId) -> ChangeSet {
    ChangeSet {
        project_id: id.clone(),
        changes: vec![ResourceChange {
            resource: Resource::Messages,
            id: ResourceId::Named(id.to_string()),
            facets: vec![Facet::Summary],
        }],
    }
}

impl FileStore {
    /// Every summary of a project, dismissed ones included, newest first (by the end of the
    /// window). A summary that cannot be read is skipped.
    pub fn summaries(&self, project: &ProjectId) -> Result<Vec<Summary>, CliError> {
        project_dir_checked(&self.shared, project)?;
        let mut found: Vec<Summary> = rows::all(&self.shared, project.as_str())?
            .iter()
            .filter_map(|doc| serde_json::from_str::<Summary>(doc).ok())
            .collect();
        found.sort_by(|a, b| (b.to, &b.id).cmp(&(a.to, &a.id)));
        Ok(found)
    }

    /// Store a summary. Returns `false` when a summary with that id is already stored, in which
    /// case nothing is written.
    pub fn append_summary(&self, project: &ProjectId, summary: &Summary) -> Result<bool, CliError> {
        let project_dir = project_dir_checked(&self.shared, project)?;
        let _lock = WriteLock::acquire(&layout::write_lock(&project_dir))?;
        let doc = serde_json::to_string(summary)
            .map_err(|e| io::write_error(&format!("summaries/{}", summary.id), e))?;
        rows::write(&self.shared, project.as_str(), |tx| {
            if rows::read(tx, project.as_str(), &summary.id)?.is_some() {
                return Ok((false, false));
            }
            rows::put(tx, project.as_str(), &summary.id, &doc)?;
            Ok((true, true))
        })
    }

    /// Dismiss one summary: set `dismissed` and nothing else, so other fields, including ones
    /// this build does not know, stay as they are. Dismissing a summary that is already dismissed
    /// changes nothing.
    pub fn dismiss_summary(&self, project: &ProjectId, id: &str) -> Result<Summary, CliError> {
        let project_dir = project_dir_checked(&self.shared, project)?;
        let _lock = WriteLock::acquire(&layout::write_lock(&project_dir))?;
        let not_found = || CliError::MessageNotFound { id: id.to_string() };
        rows::write(&self.shared, project.as_str(), |tx| {
            let doc = rows::read(tx, project.as_str(), id)?.ok_or_else(not_found)?;
            let mut value: serde_json::Value =
                serde_json::from_str(&doc).map_err(|_| not_found())?;
            let current: Summary =
                serde_json::from_value(value.clone()).map_err(|_| not_found())?;
            if current.dismissed {
                return Ok((current, false));
            }
            value["dismissed"] = serde_json::Value::Bool(true);
            let changed: Summary =
                serde_json::from_value(value.clone()).map_err(|_| not_found())?;
            let text = serde_json::to_string(&value)
                .map_err(|e| io::write_error(&format!("summaries/{id}"), e))?;
            rows::put(tx, project.as_str(), id, &text)?;
            Ok((changed, true))
        })
    }

    /// The end of the newest window any summary of the project covers, if there is one.
    pub fn latest_summary_end(&self, project: &ProjectId) -> Option<DateTime<Utc>> {
        self.summaries(project).ok()?.first().map(|s| s.to)
    }
}

pub mod rows;
mod set_aside;
pub use set_aside::SettledPlace;
mod stock;
#[cfg(test)]
mod tests;
