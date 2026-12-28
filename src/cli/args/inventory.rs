//! Arguments of `inventory`: many task updates in one call.

use std::path::PathBuf;

use clap::Args;

use super::enums::ActorArg;

#[derive(Args, Debug)]
#[command(
    after_help = "Takes stock of the tasks in one call. The file holds {\"items\": [...]} or a bare array; each item names a task by \"id\" and may set:\n  \"lane\": \"backlog\" | \"todo\" | \"doing\" | \"done\"\n  \"state\": \"idle\" | \"running\" | \"paused\"\n  \"title\", \"description\" (the whole TASK.md text)\n  \"plannedVersion\": a version name, or null to remove the plan\n  \"history\": a work note to append\nThe items are applied in order; within an item the text, plan, and work note come first, then the lane, then the run state; a move to Done comes last and takes no run state, since a moved task is idle. The JSON and the task IDs are checked before anything is written; a refusal of one item stops there and reports what was applied before it. The time of the inventory restarts the hook's 30-minute inventory reminder.\n\nExamples:\n  agboard --project demo inventory --file updates.json --actor ai\n  echo '{\"items\":[{\"id\":12,\"lane\":\"done\",\"history\":\"Merged.\"}]}' | agboard --project demo inventory --file - --actor ai --json"
)]
pub struct InventoryArgs {
    /// JSON file of updates; use "-" for standard input
    #[arg(long, value_name = "PATH")]
    pub file: PathBuf,
    /// Who is taking stock
    #[arg(long, value_enum, default_value = "ai")]
    pub actor: ActorArg,
}
