//! Arguments of `agboard spec`.

use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Args, Debug)]
pub struct SpecArgs {
    #[command(subcommand)]
    pub command: SpecCommand,
}

#[derive(Subcommand, Debug)]
pub enum SpecCommand {
    /// Show what a current-spec job would cover, before any code is read (public preview)
    #[command(
        after_help = "Public preview: this command and its output may change in a later version.\n\nLists the features of the project's Feature Catalog, or shows the scope of one feature: its entries, the commit that would be read, which tracked files are included or excluded and why, and the spec file that would be written. Only git metadata is read: no file content is fetched, and nothing is written. Uncommitted changes are not part of the scope.\n\nExamples:\n  agboard --project demo spec scope\n  agboard --project demo spec scope --feature AUTH_LOGIN\n  agboard --project demo spec scope --feature BILLING --title Billing --entry src/billing --entry docs/billing.md\n  agboard --project demo spec scope --feature AUTH_LOGIN --commit v1.2.0 --json"
    )]
    Scope(SpecScopeArgs),
    /// Print files or lines as committed, only those a current spec may use (public preview)
    #[command(
        after_help = "Public preview: this command and its output may change in a later version.\n\nPrints the content of files at one commit, with line numbers, for the files the scope rules include. A target is a repository-relative file, a folder (its included files, with the excluded ones skipped and counted), FILE:LINE, or FILE:START-END (1-based, inclusive). The working tree is never read, so uncommitted and untracked files cannot be read. One read prints at most 100 files and 1 MiB. Nothing is written.\n\nExamples:\n  agboard --project demo spec read src/auth/login.rs:10-40\n  agboard --project demo spec read src/auth tests/auth.rs --commit v1.2.0\n  agboard --project demo spec read src/auth/login.rs --json"
    )]
    Read(SpecReadArgs),
    /// Check the evidence references of a current-spec draft against a commit (public preview)
    #[command(
        after_help = "Public preview: this command and its output may change in a later version.\n\nChecks a Markdown draft (a path, or - for standard input; up to 2 MiB). Each list item and paragraph needs one status tag ([confirmed], [unverified], [conflict], [test-read], [test-passed], [test-failed], or the Japanese 確認済み, 未確認, 矛盾, テスト未実行, テスト成功, テスト失敗), and every tag except [unverified] needs a reference in an inline code span: PATH:START-END, PATH:LINE, optionally followed by #SYMBOL. Each reference must point at an included file of the commit, inside its lines, and the symbol must occur in them. The commit is --commit, or source_commit in the draft's front matter. The result is a report and exit status 0 either way. Only the draft and the commit are read; nothing is written.\n\nExamples:\n  agboard --project demo spec check draft.md\n  agboard --project demo spec check draft.md --commit v1.2.0 --json\n  cat draft.md | agboard --project demo spec check -"
    )]
    Check(SpecCheckArgs),
    /// Save a reviewed current-spec draft as the feature's SPEC.md in the project's Docs (public preview)
    #[command(
        after_help = "Public preview: this command and its output may change in a later version.\n\nSaves a draft that the user reviewed and asked to save. The draft must be a feature spec of --feature (front matter kind: feature and the same id) and pass spec check with no problem; otherwise nothing is written. The destination is the feature's spec file, as spec scope shows it: the catalog feature's SPEC.md, which is replaced, or a new SPEC.md. --base says what the file must still be: new when spec scope reported no destination revision, else that revision. When the file was changed, created, or removed since then, the save fails with spec_save_conflict and writes nothing. The file is written to a hidden temporary file first and moved into place in one step, so the Docs never list a partial file.\n\nExamples:\n  agboard --project demo spec save draft.md --feature AUTH_LOGIN --base 3f5a...e1\n  agboard --project demo spec save draft.md --feature BILLING --base new --json"
    )]
    Save(SpecSaveArgs),
    /// Compare a feature's saved spec with a newer commit of the code (public preview)
    #[command(
        after_help = "Public preview: this command and its output may change in a later version.\n\nReads the feature's SPEC.md in the project's Docs and compares the commit it was read at (source_commit in its front matter) with --commit. Each statement is same, moved (its evidence lines moved or the file was renamed, with the same content), changed (a line of its evidence changed: the behavior may differ), or removed (the file, the symbol, or its place in the scope is gone). Files added, removed, or renamed under the feature's code_refs, and tests added or removed beside the tests the spec cites, are listed as candidates. The outcome is same when nothing differs (no new spec is needed), moved, changed, or no_baseline when there is no spec or source_commit to compare (write the current spec from the start). With --write-draft, a new file gets the spec with source_commit set to the compared commit and the moved references updated, for the review; it is written only when something differs, and never over an existing file. Only git objects and the spec are read; the Docs are not changed.\n\nExamples:\n  agboard --project demo spec diff --feature AUTH_LOGIN\n  agboard --project demo spec diff --feature AUTH_LOGIN --commit v1.3.0 --json\n  agboard --project demo spec diff --feature AUTH_LOGIN --write-draft update.md"
    )]
    Diff(SpecDiffArgs),
}

#[derive(Args, Debug)]
pub struct SpecDiffArgs {
    /// The feature whose saved spec to compare
    #[arg(long, value_name = "ID")]
    pub feature: String,
    /// The commit, tag, or branch to compare with (default: HEAD)
    #[arg(long, value_name = "REV")]
    pub commit: Option<String>,
    /// The bound folder whose repository to read (default: the first bound folder that exists)
    #[arg(long, value_name = "PATH")]
    pub folder: Option<PathBuf>,
    /// A new file to write the draft of the update to (only when something differs)
    #[arg(long, value_name = "PATH")]
    pub write_draft: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct SpecScopeArgs {
    /// The feature ID: one of the catalog, or a new one (upper-case letters, digits, underscores)
    #[arg(long, value_name = "ID")]
    pub feature: Option<String>,
    /// The feature's title when it is not in the catalog (default: the ID)
    #[arg(long, value_name = "TEXT", requires = "feature")]
    pub title: Option<String>,
    /// A repository-relative file or folder to read; repeat it. A catalog feature defaults to its code_refs
    #[arg(long, value_name = "PATH", requires = "feature")]
    pub entry: Vec<String>,
    /// The commit, tag, or branch to read (default: HEAD)
    #[arg(long, value_name = "REV")]
    pub commit: Option<String>,
    /// The bound folder whose repository to read (default: the first bound folder that exists)
    #[arg(long, value_name = "PATH")]
    pub folder: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct SpecReadArgs {
    /// A repository-relative file, a folder, or FILE:LINE or FILE:START-END
    #[arg(value_name = "TARGET", required = true)]
    pub targets: Vec<String>,
    /// The commit, tag, or branch to read (default: HEAD)
    #[arg(long, value_name = "REV")]
    pub commit: Option<String>,
    /// The bound folder whose repository to read (default: the first bound folder that exists)
    #[arg(long, value_name = "PATH")]
    pub folder: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct SpecCheckArgs {
    /// The draft: a path to a Markdown file, or - for standard input
    #[arg(value_name = "DRAFT")]
    pub draft: String,
    /// The commit, tag, or branch to check against (default: source_commit of the draft)
    #[arg(long, value_name = "REV")]
    pub commit: Option<String>,
    /// The bound folder whose repository to read (default: the first bound folder that exists)
    #[arg(long, value_name = "PATH")]
    pub folder: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct SpecSaveArgs {
    /// The reviewed draft: a path to a Markdown file
    #[arg(value_name = "DRAFT")]
    pub draft: String,
    /// The feature the draft is the spec of
    #[arg(long, value_name = "ID")]
    pub feature: String,
    /// new, or the destination revision that spec scope --json reported when the review started
    #[arg(long, value_name = "REVISION")]
    pub base: String,
    /// The commit, tag, or branch to check against (default: source_commit of the draft)
    #[arg(long, value_name = "REV")]
    pub commit: Option<String>,
    /// The bound folder whose repository to read (default: the first bound folder that exists)
    #[arg(long, value_name = "PATH")]
    pub folder: Option<PathBuf>,
}
