//! Arguments of `lamp`: the Lamp hook that the plugin runs.

use clap::{Args, Subcommand};

use super::AgentArg;

#[derive(Args, Debug)]
pub struct LampArgs {
    #[command(subcommand)]
    pub command: LampCommand,
}

#[derive(Subcommand, Debug)]
pub enum LampCommand {
    /// Send what an agent's hook reports on standard input to the Lamp board (prints nothing)
    #[command(
        after_help = "The plugin runs this in the background on the agent's hook events. It sends only the chat's name, its folder, a tool name, a subagent type, and the state; never prompts, commands, or answers. It prints nothing, always exits 0, and gives up quickly when the server does not answer. It may start the server, but never at the end of a session or on an interrupt.\n\nExamples:\n  agboard lamp hook --agent claude\n  agboard lamp hook --agent codex"
    )]
    Hook(LampHookArgs),
}

#[derive(Args, Debug)]
pub struct LampHookArgs {
    #[arg(long, value_enum)]
    pub agent: AgentArg,
}
