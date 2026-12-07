//! Arguments of `agboard result`.

use std::path::PathBuf;

use clap::{Args, Subcommand};

use super::enums::ActorArg;

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  agboard --project demo result add 12 --title \"First draft\" --summary \"First 30 seconds are ready\" --link ./out/draft.mp4 --actor ai\n  agboard --project demo result add 12 --summary \"Top page capture\" --file top.png --key top-v1 --actor ai\n  agboard --project demo result add 12 --summary \"Mock screens\" --file 01.png --file 02.png --file 03.png --actor ai\n  agboard --project demo result add 12 --summary \"Finished\" --final --actor ai\n  agboard --project demo result add 12 --published v1.8.0 --link https://example.com/releases/v1.8.0 --summary \"Released\" --actor ai\n  agboard --project demo result ls 12"
)]
pub struct ResultArgs {
    #[command(subcommand)]
    pub command: ResultCommand,
}

#[derive(Subcommand, Debug)]
pub enum ResultCommand {
    /// List the results recorded on a task
    Ls(ResultLsArgs),
    /// Record a result for the requester; the work goes on
    Add(ResultAddArgs),
    /// Return the outcome of work done off the board to an existing task, as one result
    #[command(
        after_help = "A return is a report that changes nothing else, unless --final is given and the task is ready: --checked says what was checked, every acceptance condition is met, every other planned result is delivered, and no run or question is in progress. then it is the final result and the task completes as usual.\n\nA task in Doing that belongs to an agent is protected. From a Claude Code or Codex chat the user opened, the command then asks the user to approve this one report on the board, shows the code the board shows, and waits (exit 7 when denied, 6 when withdrawn, 5 when it expires or the wait times out). The approval covers this report on this task only. Nothing is written until it is approved, and a report approved as a report never becomes the final result. Running the same command again finds the request or the approval.\n\nExamples:\n  agboard --project demo result return 42 --summary \"Fixed the date format\" --checked \"Unit tests pass\" --link https://github.com/example/app/pull/7\n  agboard --project demo result return 42 --summary \"Fixed the date format\" --checked \"Unit tests pass\" --link https://github.com/example/app/pull/7 --final --key fix-date-1"
    )]
    Return(ResultReturnArgs),
}

#[derive(Args, Debug)]
pub struct ResultReturnArgs {
    /// ID of the task
    pub task_id: i64,
    /// What was changed (1 to 2000 characters)
    #[arg(long, value_name = "TEXT")]
    pub summary: String,
    /// What was actually checked; without it the return is a report only
    #[arg(long, value_name = "TEXT")]
    pub checked: Option<String>,
    /// The pull request or another place where the work is
    #[arg(long, value_name = "URL_OR_PATH")]
    pub link: Option<String>,
    /// Ask for the final result; it is recorded only when the task is ready, and a report otherwise
    #[arg(long = "final")]
    pub is_final: bool,
    /// Key that makes a retry safe; by default it is derived from the content
    #[arg(long, value_name = "KEY")]
    pub key: Option<String>,
    /// Seconds to wait for the user's approval when the task is protected, 1 to 600 (default 600); the request expires after 10 minutes
    #[arg(long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..=600))]
    pub timeout: Option<u64>,
    /// Seconds between waiting lines, 10 to 600
    #[arg(long, value_name = "SECONDS", default_value_t = 60, value_parser = clap::value_parser!(u64).range(10..=600))]
    pub heartbeat: u64,
    /// When the task is protected, ask for the approval and return at once without waiting; run the same command again to write the report once it is approved
    #[arg(long)]
    pub no_wait: bool,
}

#[derive(Args, Debug)]
pub struct ResultLsArgs {
    /// ID of the task
    pub task_id: i64,
}

#[derive(Args, Debug)]
pub struct ResultAddArgs {
    /// ID of the task
    pub task_id: i64,
    /// Heading of the result (1 to 80 characters, one line); without it the first sentence of the summary is used
    #[arg(long, value_name = "TEXT")]
    pub title: Option<String>,
    /// Short text that says what the requester can look at (1 to 2000 characters)
    #[arg(long, value_name = "TEXT", required_unless_present = "plan")]
    pub summary: Option<String>,
    /// Deliver this result against a result plan of the task (such as RP-2); its content is the default summary and title, and a final plan makes the result final
    #[arg(long, value_name = "RP-N", conflicts_with = "published")]
    pub plan: Option<String>,
    /// Image of the result (PNG, JPEG, WebP, or GIF), stored as an attachment of the task; repeat it to put several images (up to 20, in order) on one result
    #[arg(long, value_name = "PATH")]
    pub file: Vec<PathBuf>,
    /// Link or storage location of the main artifact
    #[arg(long, value_name = "URL_OR_PATH")]
    pub link: Option<String>,
    /// Record that the task was published in this version (needs --link to what was published); allowed even on a Done task, and the summary gains a `Published: VERSION` line
    #[arg(
        long,
        value_name = "VERSION",
        requires = "link",
        conflicts_with = "is_final"
    )]
    pub published: Option<String>,
    /// Mark the result as the final one; without it the result is in progress
    #[arg(long = "final")]
    pub is_final: bool,
    /// Key that makes a retry safe; by default it is derived from the content
    #[arg(long, value_name = "KEY")]
    pub key: Option<String>,
    /// Who is making this change
    #[arg(long, value_enum, required = true)]
    pub actor: ActorArg,
}
