//! What `spec check` answers with.

use serde::Serialize;

use super::refs::Status;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProblemKind {
    /// The item has no status tag.
    Unmarked,
    SeveralStatuses,
    /// The status needs a reference and the item has none.
    NoEvidence,
    /// The referenced file is not tracked at the commit, or is excluded from the scope.
    NotInScope,
    BadLines,
    SymbolNotFound,
    /// An HTML comment is never closed, so it hides the rest of the draft.
    UnclosedComment,
}

impl ProblemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ProblemKind::Unmarked => "unmarked",
            ProblemKind::SeveralStatuses => "several_statuses",
            ProblemKind::NoEvidence => "no_evidence",
            ProblemKind::NotInScope => "not_in_scope",
            ProblemKind::BadLines => "bad_lines",
            ProblemKind::SymbolNotFound => "symbol_not_found",
            ProblemKind::UnclosedComment => "unclosed_comment",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckCommit {
    pub sha: String,
    pub short_sha: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub statements: usize,
    pub confirmed: usize,
    pub unverified: usize,
    pub conflict: usize,
    pub test_read: usize,
    pub test_passed: usize,
    pub test_failed: usize,
    pub references: usize,
    pub broken_references: usize,
}

impl Counts {
    pub(super) fn count(&mut self, status: Status) {
        match status {
            Status::Confirmed => self.confirmed += 1,
            Status::Unverified => self.unverified += 1,
            Status::Conflict => self.conflict += 1,
            Status::TestRead => self.test_read += 1,
            Status::TestPassed => self.test_passed += 1,
            Status::TestFailed => self.test_failed += 1,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefReport {
    pub text: String,
    pub path: String,
    pub start: usize,
    pub end: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<ProblemKind>,
}

/// One item of the draft. `status` is null when it has no tag or several.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Statement {
    pub line: usize,
    pub status: Option<Status>,
    pub text: String,
    pub references: Vec<RefReport>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub line: usize,
    pub kind: ProblemKind,
    pub detail: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckReport {
    pub ok: bool,
    pub draft: String,
    pub commit: CheckCommit,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub counts: Counts,
    pub statements: Vec<Statement>,
    pub problems: Vec<Problem>,
}
