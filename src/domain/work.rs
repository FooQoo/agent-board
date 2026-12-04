use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::foundation::text::derive_result_title;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Assignee {
    Ai,
    Human,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Actor {
    Ai,
    Human,
}

/// A person is still writing a task or epic: the edit lock. An agent cannot
/// change it while it is held. `None` is a task or epic nobody holds. A person
/// holds it in the browser, on a Backlog card as well as on a normal one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Draft {
    /// A person's work in progress in the browser.
    Human,
}

impl Draft {
    /// Read a stored `draft`. Files written before the owner was recorded hold
    /// `isDraft` as a boolean: `true` is a person's draft, `false` is none.
    /// `"ai"`, written by earlier versions, is not accepted: the file is
    /// reported as invalid.
    pub fn deserialize_stored<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Draft>, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Stored {
            Flag(bool),
            Owner(Draft),
        }
        Ok(match Option::<Stored>::deserialize(deserializer)? {
            None | Some(Stored::Flag(false)) => None,
            Some(Stored::Flag(true)) => Some(Draft::Human),
            Some(Stored::Owner(owner)) => Some(owner),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeContext {
    pub actor: Actor,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTask {
    pub title: String,
    pub description: String,
    pub assignee: Assignee,
    pub actor: Actor,
    /// The edit lock the task starts with.
    pub draft: Option<Draft>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed<T> {
    pub value: T,
    pub changed: bool,
}

/// Metadata for an image attached to a task. The image bytes are deliberately
/// excluded from snapshots and are returned only by an explicit read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub name: String,
    pub media_type: String,
    pub size: i64,
    #[serde(with = "crate::clock::serde_utc")]
    pub created_at: DateTime<Utc>,
}

/// Whether a recorded result is an intermediate one or the final one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResultKind {
    /// A first or intermediate result delivered while the work goes on.
    Progress,
    /// The result of the finished work.
    Final,
}

impl ResultKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Progress => "progress",
            Self::Final => "final",
        }
    }
}

/// A result delivered to the requester: a short summary, optionally with an
/// image (an attachment of the same task) and a link to the main artifact.
/// `version` counts up from 1 within the task and never changes or repeats;
/// `key` identifies the delivery, so a retry finds the entry it already made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "StoredTaskResult", rename_all = "camelCase")]
pub struct TaskResult {
    pub version: u32,
    pub key: String,
    pub kind: ResultKind,
    /// The heading of the result, at most `MAX_RESULT_TITLE_CHARS` characters.
    /// It is the title the agent gave or, for a result recorded without one,
    /// the first sentence of the summary (see `derive_result_title`), so it is
    /// always present.
    pub title: String,
    pub summary: String,
    /// The image of a result that has exactly one. Written for one image so
    /// that the file stays readable by older versions; see `image_ids`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment_id: Option<String>,
    /// The images of a result that has several, in the order they were given.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachment_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// The result plan (`RP-<n>`, from the task's `resultPlans`) this result delivers; absent
    /// for a result recorded without `--plan`. A plan counts as delivered while a saved result
    /// carries its ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_id: Option<String>,
    #[serde(with = "crate::clock::serde_utc")]
    pub at: DateTime<Utc>,
}

/// `task.json` entry of a result as stored: `title` is absent from results
/// recorded before titles existed, and is derived when the entry is read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredTaskResult {
    version: u32,
    key: String,
    kind: ResultKind,
    #[serde(default)]
    title: Option<String>,
    summary: String,
    #[serde(default)]
    attachment_id: Option<String>,
    #[serde(default)]
    attachment_ids: Vec<String>,
    #[serde(default)]
    link: Option<String>,
    #[serde(default)]
    plan_id: Option<String>,
    #[serde(with = "crate::clock::serde_utc")]
    at: DateTime<Utc>,
}

impl From<StoredTaskResult> for TaskResult {
    fn from(s: StoredTaskResult) -> Self {
        let title = s
            .title
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| derive_result_title(&s.summary));
        Self {
            version: s.version,
            key: s.key,
            kind: s.kind,
            title,
            summary: s.summary,
            attachment_id: s.attachment_id,
            attachment_ids: s.attachment_ids,
            link: s.link,
            plan_id: s.plan_id,
            at: s.at,
        }
    }
}

impl TaskResult {
    /// Every image of the result in order, whichever field holds them.
    pub fn image_ids(&self) -> Vec<&str> {
        if self.attachment_ids.is_empty() {
            self.attachment_id.iter().map(String::as_str).collect()
        } else {
            self.attachment_ids.iter().map(String::as_str).collect()
        }
    }

    /// The images as the fields store them: one image in `attachmentId`, two
    /// or more in `attachmentIds`.
    pub fn with_images(mut self, ids: Vec<String>) -> Self {
        if ids.len() == 1 {
            self.attachment_id = ids.into_iter().next();
            self.attachment_ids = Vec::new();
        } else {
            self.attachment_id = None;
            self.attachment_ids = ids;
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentInput {
    pub id: String,
    pub name: String,
    pub bytes: Vec<u8>,
}
