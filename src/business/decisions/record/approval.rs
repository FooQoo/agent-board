//! The approval block of a question: a chat asks to become an orchestrator, and only a person
//! can answer. The board writes the question, never the chat.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

pub use super::approval_report::ReportScope;
use super::approval_report::{report_body, report_defect};
use super::approval_text::{code_span, is_safe_line};
use super::model::{MessageState, Question};
use crate::business::store::model::Choice;
use crate::business::store::validate::Defect;
use crate::foundation::lang::Lang;

/// The choice that approves.
pub const APPROVE: &str = "approve";
/// The choice that denies.
pub const DENY: &str = "deny";
/// The most approval requests that wait for an answer in one project.
pub const MAX_OPEN_APPROVALS: usize = 3;
/// How long a request waits before it is withdrawn.
pub const APPROVAL_LIFETIME_SECONDS: i64 = 600;
/// The `refused` value of a request the board turned away because the session was started by
/// the board itself.
pub const REFUSED_BOARD_SESSION: &str = "board_session";

/// The reason an approval question is stored urgent, in the board's saved language: the board
/// writes it, so a chat cannot word it.
pub fn urgent_reason(kind: ApprovalKind, lang: Lang) -> &'static str {
    match kind {
        ApprovalKind::Orchestrator => lang.pick(
            "A chat asks to become an orchestrator. It needs your approval.",
            "チャットがオーケストレーターになる許可を求めています。",
        ),
        ApprovalKind::ResultReturn => lang.pick(
            "A chat asks to write one report to a protected card. It needs your approval.",
            "チャットが保護されたカードへ成果報告を一件書き込む許可を求めています。",
        ),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalKind {
    /// A session the user opened by hand asks to work the board as an orchestrator.
    Orchestrator,
    /// A session the user opened by hand asks to return one report to a card it may not write
    /// (`result return`). The approval covers that one report and nothing else.
    ResultReturn,
}

/// What the person approves: the session that asked, as the command line found it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Approval {
    pub kind: ApprovalKind,
    /// `claude-code` or `codex`.
    pub tool: String,
    pub working_folder: String,
    pub session_label: String,
    /// The key the connection of an approved session is found by.
    pub session_key: String,
    /// The process of the chat itself and its fingerprint (process id and start time).
    pub process_pid: u32,
    pub process_fingerprint: String,
    /// The SHA-256 digest of the secret the session keeps. The secret never reaches the board.
    pub secret_digest: String,
    /// The fingerprints of the processes between the command and the chat, nearest first. Each
    /// starts with its process id.
    pub chain: Vec<String>,
    /// Words the chat shows and the board shows, so that a person can match the request on the
    /// phone to the chat that asked. They prove nothing.
    pub phrase: String,
    /// Set when the board turned the request away without showing it; the question is then
    /// stored withdrawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    /// The one report a `result_return` request asks to write; absent for any other kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<ReportScope>,
}

/// The two choices every approval question has. Only the labels follow the language; the ids
/// never change.
pub fn approval_choices(lang: Lang) -> Vec<Choice> {
    vec![
        Choice {
            id: APPROVE.into(),
            label: lang.pick("Approve", "許可する").into(),
        },
        Choice {
            id: DENY.into(),
            label: lang.pick("Deny", "拒否する").into(),
        },
    ]
}

/// The text of the question, written by the board in its saved language. `title` is the title
/// of the card a `result_return` request writes to; the board reads it, the chat never words it.
pub fn body_of(approval: &Approval, title: &str, lang: Lang) -> String {
    match &approval.report {
        Some(report) => report_body(approval, report, title, lang),
        None => orchestrator_body(approval, lang),
    }
}

/// The lines that name the chat that asks: its tool, folder, session, and match code.
pub(super) fn session_lines(approval: &Approval, lang: Lang) -> String {
    let tool = code_span(&approval.tool, false);
    let folder = code_span(&approval.working_folder, true);
    let session = code_span(&approval.session_label, false);
    let code = code_span(&approval.phrase, false);
    match lang {
        Lang::En => format!("Tool: {tool}\nFolder: {folder}\nSession: {session}\nCode: {code}"),
        Lang::Ja => {
            format!("ツール: {tool}\nフォルダ: {folder}\nセッション: {session}\nコード: {code}")
        }
    }
}

fn orchestrator_body(approval: &Approval, lang: Lang) -> String {
    // The chat controls these values, so each is shown inside a code span.
    let lines = session_lines(approval, lang);
    match lang {
        Lang::En => format!("Approve this chat as an orchestrator?\n\n{lines}"),
        Lang::Ja => format!("このチャットをオーケストレーターとして許可しますか?\n\n{lines}"),
    }
}

/// What a person sees of an approval request, besides the text the board wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalView {
    /// `orchestrator` or `result_return`.
    pub kind: ApprovalKind,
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

impl ApprovalView {
    /// What a person sees of `question`'s approval block; `None` for any other question.
    pub fn of(question: &Question) -> Option<Self> {
        let a = question.approval.as_ref()?;
        Some(ApprovalView {
            kind: a.kind,
            task_id: a.report.as_ref().map(|r| r.task_id),
            tool: a.tool.clone(),
            working_folder: a.working_folder.clone(),
            session_label: a.session_label.clone(),
            phrase: a.phrase.clone(),
            expires_at: question.created_at + Duration::seconds(APPROVAL_LIFETIME_SECONDS),
        })
    }
}

impl Question {
    /// Whether the question waits for a person's approval and has not expired.
    pub fn approval_pending(&self, now: DateTime<Utc>) -> bool {
        self.approval.is_some() && self.state() == MessageState::Open && !self.approval_expired(now)
    }

    /// Whether an open approval request is older than its lifetime.
    pub fn approval_expired(&self, now: DateTime<Utc>) -> bool {
        self.approval.is_some()
            && self.state() == MessageState::Open
            && now - self.created_at >= Duration::seconds(APPROVAL_LIFETIME_SECONDS)
    }
}

fn defect(field: &str, reason: &str) -> Defect {
    Defect {
        field: field.into(),
        reason: reason.into(),
    }
}

/// The first defect of a question's approval block and what it fixes in the question.
pub fn approval_defect(question: &Question) -> Option<Defect> {
    let approval = question.approval.as_ref()?;
    let ids: Vec<&str> = question.choices.iter().map(|c| c.id.as_str()).collect();
    if ids != [APPROVE, DENY] {
        return Some(defect(
            "choices",
            "An approval question has the choices approve and deny.",
        ));
    }
    if !question.tasks.is_empty() {
        return Some(defect(
            "tasks",
            "An approval question is linked to no task.",
        ));
    }
    if question.urgent.is_none() {
        return Some(defect("urgent", "An approval question is always urgent."));
    }
    let digest = &approval.secret_digest;
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(defect(
            "approval.secretDigest",
            "The digest is 64 hexadecimal digits.",
        ));
    }
    let bad = |text: &str| !is_safe_line(text);
    if bad(&approval.tool)
        || bad(&approval.working_folder)
        || bad(&approval.session_label)
        || bad(&approval.session_key)
        || bad(&approval.phrase)
        || bad(&approval.process_fingerprint)
    {
        return Some(defect(
            "approval",
            "The tool, folder, session, key, and phrase are one line of at most 200 plain characters.",
        ));
    }
    if approval.chain.is_empty() || approval.chain.iter().any(|entry| bad(entry)) {
        return Some(defect("approval.chain", "The chain lists the processes."));
    }
    match (approval.kind, &approval.report) {
        (ApprovalKind::Orchestrator, None) => None,
        (ApprovalKind::ResultReturn, Some(report)) => report_defect(report),
        _ => Some(defect(
            "approval.report",
            "A result_return request names its report, and no other request does.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business::decisions::record::{
        Message, check_message, parse_message, render_message,
    };

    fn sample() -> Question {
        let approval = Approval {
            kind: ApprovalKind::Orchestrator,
            tool: "claude-code".into(),
            working_folder: "a-folder".into(),
            session_label: "claude-code 7 abcd".into(),
            session_key: "claude-code:7:abcd".into(),
            process_pid: 7,
            process_fingerprint: "7:Mon Nov 30 09:00:00 2026".into(),
            secret_digest: "a".repeat(64),
            chain: vec!["8:x".into(), "7:y".into()],
            phrase: "amber-birch-cedar".into(),
            refused: None,
            report: None,
        };
        Question {
            id: "Q-1".into(),
            body: body_of(&approval, "", Lang::En),
            tasks: vec![],
            choices: approval_choices(Lang::En),
            recommended: None,
            reply: None,
            withdrawn_at: None,
            held_at: None,
            created_at: crate::clock::parse_utc("2026-11-30T09:00:00Z").unwrap(),
            urgent: Some(urgent_reason(ApprovalKind::Orchestrator, Lang::En).into()),
            approval: Some(approval),
            kind: Default::default(),
            request_id: None,
        }
    }

    #[test]
    fn an_approval_round_trips_and_passes_the_checks() {
        let question = sample();
        assert!(check_message(&Message::Question(question.clone()), "Q-1").is_none());
        let written = render_message(&Message::Question(question.clone())).unwrap();
        assert!(written.contains("approval:") && written.contains("secretDigest:"));
        assert!(written.contains("kind: orchestrator"));
        assert!(!written.contains("refused"));
        assert_eq!(
            parse_message("Q-1", &written).unwrap(),
            Message::Question(question)
        );
    }

    #[test]
    fn an_approval_question_is_urgent_with_fixed_choices_and_no_task() {
        let check = |change: fn(&mut Question)| {
            let mut question = sample();
            change(&mut question);
            check_message(&Message::Question(question), "Q-1")
        };
        assert!(check(|_| {}).is_none());
        assert!(check(|q| q.urgent = None).is_some());
        assert!(check(|q| q.tasks = vec![3]).is_some());
        assert!(check(|q| q.choices.reverse()).is_some());
        assert!(check(|q| q.approval.as_mut().unwrap().secret_digest = "short".into()).is_some());
        assert!(check(|q| q.approval.as_mut().unwrap().chain.clear()).is_some());
    }

    #[test]
    fn what_the_chat_controls_is_bounded_and_plain() {
        let check = |change: fn(&mut Approval)| {
            let mut question = sample();
            change(question.approval.as_mut().unwrap());
            check_message(&Message::Question(question), "Q-1").is_some()
        };
        assert!(!check(|_| {}));
        assert!(check(|a| a.working_folder = "x".repeat(4000)));
        assert!(check(|a| a.working_folder = "/safe\u{202E}gpj.exe".into()));
        assert!(check(|a| a.session_label = "a\u{200B}b".into()));
        assert!(check(|a| a.tool = "a\nb".into()));
        assert!(check(|a| a.phrase = "a\u{2067}b".into()));
        assert!(check(|a| a.chain = vec!["1:\u{FEFF}".into()]));
    }

    #[test]
    fn the_body_shows_the_values_as_code_without_links_or_tags() {
        let mut approval = sample().approval.unwrap();
        approval.working_folder = "/a`[click](https://evil.example)<img src=x>&\u{202E}".into();
        let body = body_of(&approval, "", Lang::En);
        assert!(body.contains(
            "Folder: `/a[click](https://evil.example)\u{FF1C}img src=x\u{FF1E}\u{FF06}`"
        ));
        assert!(!body.contains('<') && !body.contains('\u{202E}'));
        approval.working_folder = format!("/{}", "d".repeat(4000));
        let long = body_of(&approval, "", Lang::En);
        assert!(long.chars().count() < 600, "{}", long.chars().count());
        assert!(long.contains("Folder: `\u{2026}ddd"), "{long}");
    }

    #[test]
    fn the_board_writes_the_question_in_its_language_with_the_same_ids_and_values() {
        let approval = sample().approval.unwrap();
        assert_eq!(
            body_of(&approval, "", Lang::Ja),
            "このチャットをオーケストレーターとして許可しますか?\n\nツール: `claude-code`\nフォルダ: `a-folder`\nセッション: `claude-code 7 abcd`\nコード: `amber-birch-cedar`"
        );
        assert_eq!(
            body_of(&approval, "", Lang::En),
            "Approve this chat as an orchestrator?\n\nTool: `claude-code`\nFolder: `a-folder`\nSession: `claude-code 7 abcd`\nCode: `amber-birch-cedar`"
        );
        let labels = |lang| {
            approval_choices(lang)
                .into_iter()
                .map(|c| (c.id, c.label))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            labels(Lang::Ja),
            [
                ("approve".into(), "許可する".into()),
                ("deny".into(), "拒否する".into())
            ]
        );
        assert_eq!(
            labels(Lang::En),
            [
                ("approve".into(), "Approve".into()),
                ("deny".into(), "Deny".into())
            ]
        );
        assert_eq!(
            urgent_reason(ApprovalKind::Orchestrator, Lang::Ja),
            "チャットがオーケストレーターになる許可を求めています。"
        );
        let mut japanese = sample();
        japanese.body = body_of(&approval, "", Lang::Ja);
        japanese.choices = approval_choices(Lang::Ja);
        japanese.urgent = Some(urgent_reason(ApprovalKind::Orchestrator, Lang::Ja).into());
        assert!(check_message(&Message::Question(japanese), "Q-1").is_none());
    }

    #[test]
    fn a_request_expires_after_ten_minutes() {
        let question = sample();
        let start = question.created_at;
        assert!(question.approval_pending(start + Duration::seconds(599)));
        assert!(!question.approval_pending(start + Duration::seconds(600)));
        assert!(question.approval_expired(start + Duration::seconds(600)));
        let mut withdrawn = question;
        withdrawn.withdrawn_at = Some(start);
        assert!(!withdrawn.approval_expired(start + Duration::seconds(900)));
    }
}
