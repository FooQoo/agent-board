//! A final result the board holds while the card has acceptance conditions that are not met.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// The final result an agent tried to record while conditions were unmet, kept in `task.json`
/// until the person answers the question that was filed. Nothing here is a saved result yet.
///
/// The text fields are the cleaned values the result would have been saved with. The images of
/// the delivery are stored as ordinary task attachments right away; `attachment_ids` names them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct HeldFinal {
    /// The question (`Q-<n>`) asked of the person; `None` until it is filed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question_id: Option<String>,
    pub title: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// The key the result is saved with.
    pub key: String,
    /// The result plan the result delivers, when it is bound to one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachment_ids: Vec<String>,
    /// The acceptance conditions (`AC-<n>`) that were not met when the result was held.
    pub unmet: Vec<String>,
    #[serde(with = "crate::clock::serde_utc")]
    pub at: DateTime<Utc>,
}
