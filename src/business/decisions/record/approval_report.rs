//! The report a `result_return` request asks to write: one result on one card, with the words
//! the chat sent. A person approves exactly this report; the board compares it again with what
//! the chat sends before it writes, so the approval covers nothing else.

use serde::{Deserialize, Serialize};

use super::approval::{Approval, session_lines};
use super::approval_text::{code_span, is_safe_line, is_unsafe_char};
use crate::business::store::validate::Defect;
use crate::foundation::lang::Lang;

/// The most characters of the summary, the checks, or the link of a report.
const MAX_REPORT_CHARS: usize = 2_000;

/// The one report a person approves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ReportScope {
    /// The card the report is written to.
    pub task_id: i64,
    /// The key of the result, so a retry finds the one result the approval wrote.
    pub key: String,
    /// What was changed, as the chat sent it.
    pub summary: String,
    /// What was checked, as the chat sent it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<String>,
    /// Where the work is, as the chat sent it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// The chat asked for the final result (`--final`).
    #[serde(default)]
    pub finish: bool,
    /// The report would have been the final result when the request was made. When it is
    /// `false` the approval never lets it become the final result, whatever the card is later.
    #[serde(default)]
    pub as_final: bool,
}

fn defect(field: &str, reason: &str) -> Defect {
    Defect {
        field: field.into(),
        reason: reason.into(),
    }
}

fn bad_text(text: &str) -> bool {
    let count = text.trim().chars().count();
    count == 0 || count > MAX_REPORT_CHARS
}

/// The first defect of the report a request names.
pub(super) fn report_defect(report: &ReportScope) -> Option<Defect> {
    if report.task_id <= 0 {
        return Some(defect("approval.report.taskId", "The card is a task ID."));
    }
    if !is_safe_line(&report.key) {
        return Some(defect("approval.report.key", "The key is one plain line."));
    }
    if bad_text(&report.summary) || report.checked.as_deref().is_some_and(bad_text) {
        return Some(defect(
            "approval.report",
            "The summary and the checks are 1 to 2000 characters.",
        ));
    }
    if report
        .link
        .as_deref()
        .is_some_and(|link| bad_text(link) || link.chars().any(char::is_control))
    {
        return Some(defect(
            "approval.report.link",
            "The link is one line of 1 to 2000 characters.",
        ));
    }
    if report.as_final && !report.finish {
        return Some(defect(
            "approval.report.asFinal",
            "Only a report that asks to finish can be the final result.",
        ));
    }
    None
}

/// `text` as a fenced block that nothing can close: backticks and the characters HTML reads are
/// replaced by their full-width look-alikes, and invisible characters are removed.
fn fenced(text: &str) -> String {
    let inner: String = text
        .chars()
        .filter(|c| *c == '\n' || !is_unsafe_char(*c))
        .map(|c| match c {
            '`' => '\u{FF40}',
            '<' => '\u{FF1C}',
            '>' => '\u{FF1E}',
            '&' => '\u{FF06}',
            other => other,
        })
        .collect();
    format!("```text\n{}\n```", inner.trim())
}

/// The text of a `result_return` request, written by the board in its saved language. The
/// person reads the card, whether it becomes the final result, and every word of the report.
pub(super) fn report_body(
    approval: &Approval,
    report: &ReportScope,
    title: &str,
    lang: Lang,
) -> String {
    let id = report.task_id;
    let title = code_span(title, false);
    let lines = session_lines(approval, lang);
    let summary = fenced(&report.summary);
    let mut body = match lang {
        Lang::En => format!(
            "Allow this chat to write one report to #{id} {title}? It allows this report only: no other card, no run, stop, or change of agent.\n\n{lines}\n\nRecorded as: {}\n\nWhat was changed:\n{summary}",
            if report.as_final {
                "the final result, when the card is still ready"
            } else {
                "a report (not the final result)"
            }
        ),
        Lang::Ja => format!(
            "このチャットが #{id} {title} に成果報告を一件だけ書き込むことを許可しますか?許可はこの報告だけに使われ、ほかのカードへの書き込み、実行・停止、担当の変更には使えません。\n\n{lines}\n\n登録のされ方: {}\n\n変更したこと:\n{summary}",
            if report.as_final {
                "最終成果(保存時にもカードが完了できる状態のとき)"
            } else {
                "報告(最終成果にはしません)"
            }
        ),
    };
    if let Some(checked) = &report.checked {
        let label = lang.pick("What was checked:", "確認したこと:");
        body.push_str(&format!("\n\n{label}\n{}", fenced(checked)));
    }
    if let Some(link) = &report.link {
        let label = lang.pick("Link:", "リンク:");
        body.push_str(&format!("\n\n{label} {}", code_span(link, false)));
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope() -> ReportScope {
        ReportScope {
            task_id: 42,
            key: "fix-date-1".into(),
            summary: "Fixed the date ```format```\n<b>bold</b>".into(),
            checked: Some("Unit tests pass".into()),
            link: Some("https://example.com/pull/7".into()),
            finish: true,
            as_final: false,
        }
    }

    #[test]
    fn a_report_is_bounded_and_cannot_be_final_unless_it_asked() {
        assert!(report_defect(&scope()).is_none());
        let mut report = scope();
        report.task_id = 0;
        assert!(report_defect(&report).is_some());
        let mut report = scope();
        report.summary = "x".repeat(2001);
        assert!(report_defect(&report).is_some());
        let mut report = scope();
        report.link = Some("a\nb".into());
        assert!(report_defect(&report).is_some());
        let mut report = scope();
        report.finish = false;
        report.as_final = true;
        assert!(report_defect(&report).is_some());
    }

    #[test]
    fn the_report_is_shown_in_blocks_that_cannot_be_closed() {
        let block = fenced(&scope().summary);
        assert!(block.starts_with("```text\n") && block.ends_with("\n```"));
        assert_eq!(block.matches("```").count(), 2, "{block}");
        assert!(!block.contains('<') && !block.contains('>'));
        assert!(block.contains("＜b＞bold"));
    }
}
