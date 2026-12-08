//! What `spec diff` was asked and what it answers with.

use std::path::PathBuf;

use serde::Serialize;

use super::super::check::{CheckCommit, Status};

/// What `spec diff` was asked.
#[derive(Debug, Clone, Default)]
pub struct DiffRequest {
    pub feature: String,
    /// The commit to compare with (default: HEAD).
    pub commit: Option<String>,
    pub folder: Option<PathBuf>,
    /// Where to write a new draft: the saved spec with the moved references updated and
    /// `source_commit` set to the compared commit. Written only when the spec has differences.
    pub write_draft: Option<PathBuf>,
}

/// The answer as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// There is no saved spec to compare, or it names no commit of the repository: write the
    /// current spec from the start instead.
    NoBaseline,
    /// Nothing the spec rests on changed: no new spec is needed.
    Same,
    /// Only the lines of some evidence moved; what they say did not change.
    Moved,
    /// Evidence changed or disappeared, or files of the entries or tests were added or removed.
    Changed,
}

/// What happened to one reference, or to a statement (the worst of its references).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    /// The lines are where they were, as they were.
    Same,
    /// The lines are the same but at other line numbers or in a renamed file.
    Moved,
    /// A line of the range changed, or lines were added inside it: the behavior may differ.
    Changed,
    /// The file, or the symbol, is gone, or the file is no longer in the scope.
    Removed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefDiff {
    pub text: String,
    pub change: Change,
    /// Where the lines are at the compared commit: exact for `moved`, the lines around the
    /// change for `changed`, absent for `same` and `removed`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementDiff {
    /// The line of the saved spec the statement starts on.
    pub line: usize,
    pub status: Option<Status>,
    pub text: String,
    pub change: Change,
    pub references: Vec<RefDiff>,
}

/// Why a file that was added, removed, or renamed is a candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    /// It is under an entry of the feature (`code_refs`).
    Entry,
    /// It is a test beside the tests the spec cites (a test under an entry is `Entry`).
    Test,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileChangeKind {
    Added,
    Removed,
    Renamed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub path: String,
    pub change: FileChangeKind,
    /// The old path of a renamed file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub relation: Relation,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffCounts {
    pub statements: usize,
    pub same: usize,
    pub moved: usize,
    pub changed: usize,
    pub removed: usize,
    pub files: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffAnswer {
    pub feature: String,
    /// The spec file, relative to the Docs folder.
    pub spec_path: String,
    /// The revision of the spec file (absent when it does not exist): give it to `spec save`
    /// as `--base`.
    pub spec_revision: Option<String>,
    pub outcome: Outcome,
    /// Why there is no baseline, for `no_baseline`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The commit the spec was read at (`source_commit`).
    pub base: Option<CheckCommit>,
    /// The commit compared with.
    pub commit: CheckCommit,
    pub counts: DiffCounts,
    /// Every statement that is not `same`, in the order of the spec.
    pub statements: Vec<StatementDiff>,
    /// Files of the entries and tests that were added, removed, or renamed.
    pub files: Vec<FileDiff>,
    /// The draft written with `--write-draft`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft: Option<String>,
}
