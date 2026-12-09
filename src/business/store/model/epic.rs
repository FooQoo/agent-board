//! Epic shapes: `epic.json`, the view callers receive and the create and update inputs.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::business::store::validate::EpicId;
use crate::domain::{Attachment, Draft};

/// `epic.json`: an epic's metadata. Its document is in EPIC.md.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct EpicFile {
    pub format_version: u32,
    pub id: EpicId,
    pub name: String,
    pub color: String,
    /// Files of earlier versions hold `isDraft`, read as `draft`.
    #[serde(
        default,
        alias = "isDraft",
        deserialize_with = "Draft::deserialize_stored"
    )]
    pub draft: Option<Draft>,
    pub attachments: Vec<Attachment>,
    #[serde(with = "crate::clock::serde_utc")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "crate::clock::serde_utc")]
    pub updated_at: DateTime<Utc>,
    /// The request (`Q-<n>`) whose planning session created the epic; `None` for an epic created
    /// any other way. Set once at creation and never changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_request_id: Option<String>,
}

/// An epic as callers receive it: `epic.json` plus EPIC.md.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpicView {
    pub id: EpicId,
    pub name: String,
    pub color: String,
    pub draft: Option<Draft>,
    pub document: String,
    /// EPIC.md without its frontmatter: the text after the closing line, or the whole file when there is no closing line.
    pub body: String,
    /// The task order of the epic as waves (EPIC.md `waves`); empty when none is stored.
    pub waves: Vec<Vec<i64>>,
    /// The stored `waves` cannot be read; the order is then ignored.
    pub waves_error: bool,
    pub attachments: Vec<Attachment>,
    #[serde(with = "crate::clock::serde_utc")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "crate::clock::serde_utc")]
    pub updated_at: DateTime<Utc>,
    /// The request (`Q-<n>`) whose planning session created the epic; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan_request_id: Option<String>,
}

/// The waves of `epic` in order; cards that no wave names follow, one each, in board order.
pub fn ordered_waves(epic: &EpicView, tasks: &[super::TaskView]) -> Vec<Vec<i64>> {
    let mut members: Vec<&super::TaskView> = tasks
        .iter()
        .filter(|task| task.epic_id.as_deref() == Some(epic.id.as_str()))
        .collect();
    members.sort_by_key(|task| (task.position, task.id));
    let mut waves = if epic.waves_error {
        Vec::new()
    } else {
        epic.waves.clone()
    };
    let named: std::collections::HashSet<i64> = waves.iter().flatten().copied().collect();
    waves.extend(
        members
            .iter()
            .filter(|task| !named.contains(&task.id))
            .map(|task| vec![task.id]),
    );
    waves
}

/// The input of an epic creation. `id` is the ID as typed (folded to
/// uppercase when stored). A missing `color` gets a random one that no saved
/// epic uses. A missing or blank `document` gets the EPIC.md template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEpic {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub draft: Option<Draft>,
    pub document: Option<String>,
}

/// The fields of an epic that an update may change. `None` keeps the value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EpicUpdate {
    pub name: Option<String>,
    pub color: Option<String>,
    /// `Some(None)` clears the draft, `Some(Some(_))` sets it, `None` keeps it.
    pub draft: Option<Option<Draft>>,
    pub document: Option<String>,
    /// Refuse the update with `epic_is_draft` while a person's draft epic. The
    /// check runs under the project lock, so a finalize cannot slip past it.
    pub refuse_if_draft: bool,
}
