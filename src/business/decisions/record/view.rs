//! Messages as callers receive them: the file's fields, the derived state, and (for a
//! question) the tasks that refer to it.

use chrono::{DateTime, Utc};
use serde::Serialize;

use super::model::{AnswerVia, Message, Question, Request, question_number};
use crate::business::store::model::Choice;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum QuestionStatus {
    /// Asked during sleep mode; delivered when sleep ends.
    Held,
    Open,
    Answered,
    Withdrawn,
}

impl QuestionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            QuestionStatus::Held => "held",
            QuestionStatus::Open => "open",
            QuestionStatus::Answered => "answered",
            QuestionStatus::Withdrawn => "withdrawn",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RequestStatus {
    Open,
    Accepted,
    Withdrawn,
}

impl RequestStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            RequestStatus::Open => "open",
            RequestStatus::Accepted => "accepted",
            RequestStatus::Withdrawn => "withdrawn",
        }
    }
}

/// A reply with the label of the choice it selected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplyView {
    pub choice_id: Option<String>,
    pub choice_label: Option<String>,
    pub text: Option<String>,
    /// The names of the images attached to the answer, in `attachments/` of the question.
    pub images: Vec<String>,
    /// The absolute paths of those images. Only the CLI and the progress table fill it, so an
    /// agent can open the files; the board never sees a machine path.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub image_paths: Vec<std::path::PathBuf>,
    pub via: AnswerVia,
    #[serde(with = "crate::clock::serde_utc")]
    pub at: DateTime<Utc>,
    /// When an agent took the reply in; `null` until then.
    #[serde(with = "crate::clock::serde_opt_utc")]
    pub accepted_at: Option<DateTime<Utc>>,
}

/// What a person sees of an approval request, besides the text the board wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalView {
    /// `orchestrator` or `result_return`.
    pub kind: super::ApprovalKind,
    /// The card a `result_return` request writes to; absent for any other kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<i64>,
    pub tool: String,
    pub working_folder: String,
    pub session_label: String,
    pub phrase: String,
    /// When the request is withdrawn if nobody decided.
    #[serde(with = "crate::clock::serde_utc")]
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionView {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub from: &'static str,
    pub to: &'static str,
    pub body: String,
    pub tasks: Vec<i64>,
    pub choices: Vec<Choice>,
    pub recommended_choice_id: Option<String>,
    /// The reason the question was asked with `--urgent`, or null for an ordinary question.
    pub urgent: Option<String>,
    /// A notice: the work goes on without an answer, and no card waits on it.
    pub notice: bool,
    /// Set for the request of a chat to become an orchestrator: what the person decides on. The
    /// connection secret and the process details stay out of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval: Option<ApprovalView>,
    /// The request whose planning session asked the question; absent for any other question.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    pub reply: Option<ReplyView>,
    pub status: QuestionStatus,
    /// The unarchived tasks whose `questions` name this question, in ID order.
    pub referenced_by: Vec<i64>,
    #[serde(with = "crate::clock::serde_utc")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "crate::clock::serde_opt_utc")]
    pub withdrawn_at: Option<DateTime<Utc>>,
}

impl QuestionView {
    pub fn of(question: &Question, referenced_by: Vec<i64>) -> Self {
        let reply = question.reply.as_ref().map(|reply| ReplyView {
            choice_id: reply.choice.clone(),
            choice_label: reply.choice.as_ref().and_then(|id| {
                question
                    .choices
                    .iter()
                    .find(|c| &c.id == id)
                    .map(|c| c.label.clone())
            }),
            text: reply.text.clone(),
            images: reply.images.clone(),
            image_paths: Vec::new(),
            via: reply.via,
            at: reply.at,
            accepted_at: reply.accepted_at,
        });
        QuestionView {
            id: question.id.clone(),
            kind: "question",
            from: "ai",
            to: "human",
            body: question.body.clone(),
            tasks: question.tasks.clone(),
            choices: question.choices.clone(),
            recommended_choice_id: question.recommended.clone(),
            urgent: question.urgent.clone(),
            notice: question.is_notice(),
            approval: question.approval.as_ref().map(|a| ApprovalView {
                kind: a.kind,
                task_id: a.report.as_ref().map(|r| r.task_id),
                tool: a.tool.clone(),
                working_folder: a.working_folder.clone(),
                session_label: a.session_label.clone(),
                phrase: a.phrase.clone(),
                expires_at: question.created_at
                    + chrono::Duration::seconds(super::APPROVAL_LIFETIME_SECONDS),
            }),
            request_id: question.request_id.clone(),
            status: if question.withdrawn_at.is_some() {
                QuestionStatus::Withdrawn
            } else if question.reply.is_some() {
                QuestionStatus::Answered
            } else if question.held_at.is_some() {
                QuestionStatus::Held
            } else {
                QuestionStatus::Open
            },
            reply,
            referenced_by,
            created_at: question.created_at,
            withdrawn_at: question.withdrawn_at,
        }
    }

    /// Fill the absolute paths of the reply's images, which live in `qa/<id>/attachments/` of
    /// the project folder.
    pub fn with_image_paths(mut self, project_dir: &std::path::Path) -> Self {
        let dir = super::store::attachments_dir(&super::store::message_dir(project_dir, &self.id));
        if let Some(reply) = &mut self.reply {
            reply.image_paths = reply.images.iter().map(|name| dir.join(name)).collect();
        }
        self
    }

    pub fn number(&self) -> i64 {
        question_number(&self.id).unwrap_or(i64::MAX)
    }

    /// Whether the screens leave this question out: an approval request the board turned away,
    /// withdrew, or let expire is never shown, so a session the board started never reaches a
    /// person.
    pub fn hidden(&self, now: DateTime<Utc>) -> bool {
        self.approval.as_ref().is_some_and(|a| match self.status {
            QuestionStatus::Open => a.expires_at <= now,
            QuestionStatus::Withdrawn => true,
            _ => false,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestView {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub from: &'static str,
    pub to: &'static str,
    pub body: String,
    pub status: RequestStatus,
    /// The card the request is a note for, or null.
    pub target_task_id: Option<i64>,
    /// The note's state, way and times; null when there is no target card.
    pub delivery: Option<super::note::DeliveryView>,
    /// The planning of a request with no target card; absent until the board starts it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<super::plan::PlanView>,
    /// The agent chosen to plan a request with no target card; absent when none was chosen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    #[serde(with = "crate::clock::serde_opt_utc")]
    pub accepted_at: Option<DateTime<Utc>>,
    #[serde(with = "crate::clock::serde_opt_utc")]
    pub withdrawn_at: Option<DateTime<Utc>>,
    #[serde(with = "crate::clock::serde_utc")]
    pub created_at: DateTime<Utc>,
}

impl RequestView {
    pub fn of(request: &Request) -> Self {
        RequestView {
            id: request.id.clone(),
            kind: "request",
            from: "human",
            to: "ai",
            body: request.body.clone(),
            status: if request.withdrawn_at.is_some() {
                RequestStatus::Withdrawn
            } else if request.accepted_at.is_some() {
                RequestStatus::Accepted
            } else {
                RequestStatus::Open
            },
            target_task_id: request.target,
            delivery: super::note::DeliveryView::of(request),
            plan: super::plan::PlanView::of(request),
            agent_id: request.agent_id.clone(),
            accepted_at: request.accepted_at,
            withdrawn_at: request.withdrawn_at,
            created_at: request.created_at,
        }
    }

    pub fn number(&self) -> i64 {
        question_number(&self.id).unwrap_or(i64::MAX)
    }
}

/// Either kind of message, as `show` and `ls` print it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
#[allow(clippy::large_enum_variant)] // a question carries its choices and reply; boxing would change every caller
pub enum MessageView {
    Question(QuestionView),
    Request(RequestView),
}

impl MessageView {
    pub fn of(message: &Message, referenced_by: Vec<i64>) -> Self {
        match message {
            Message::Question(q) => MessageView::Question(QuestionView::of(q, referenced_by)),
            Message::Request(r) => MessageView::Request(RequestView::of(r)),
        }
    }

    /// The state in the words both kinds share: open, closed (answered or accepted), or
    /// withdrawn.
    pub fn state(&self) -> &'static str {
        match self {
            MessageView::Question(q) => match q.status {
                QuestionStatus::Held => "held",
                QuestionStatus::Open => "open",
                QuestionStatus::Answered => "closed",
                QuestionStatus::Withdrawn => "withdrawn",
            },
            MessageView::Request(r) => match r.status {
                RequestStatus::Open => "open",
                RequestStatus::Accepted => "closed",
                RequestStatus::Withdrawn => "withdrawn",
            },
        }
    }

    pub fn id(&self) -> &str {
        match self {
            MessageView::Question(q) => &q.id,
            MessageView::Request(r) => &r.id,
        }
    }

    pub fn number(&self) -> i64 {
        question_number(self.id()).unwrap_or(i64::MAX)
    }
}
