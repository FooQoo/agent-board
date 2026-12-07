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
    /// Show what a current-spec job would cover, before any code is read
    #[command(
        after_help = "Lists the features of the project's Feature Catalog, or shows the scope of one feature: its entries, the commit that would be read, which tracked files are included or excluded and why, and the spec file that would be written. Only git metadata is read: no file content is fetched, and nothing is written. Uncommitted changes are not part of the scope.\n\nExamples:\n  agboard --project demo spec scope\n  agboard --project demo spec scope --feature AUTH_LOGIN\n  agboard --project demo spec scope --feature BILLING --title Billing --entry src/billing --entry docs/billing.md\n  agboard --project demo spec scope --feature AUTH_LOGIN --commit v1.2.0 --json"
    )]
    Scope(SpecScopeArgs),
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
