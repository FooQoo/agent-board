//! `orchestrate`: the user's own chat asks to work the board as an orchestrator.

use clap::{Args, Subcommand};

#[derive(Args, Debug)]
pub struct OrchestrateArgs {
    #[command(subcommand)]
    pub command: OrchestrateCommand,
}

#[derive(Subcommand, Debug)]
pub enum OrchestrateCommand {
    /// Ask the user to approve this chat as an orchestrator, and wait for the answer
    Request(OrchestrateRequestArgs),
    /// Show which chat this is and where its request stands
    Status,
    /// Withdraw this chat's request and end its orchestrator connection
    End,
    /// Run a card now, as the Run button does, or resume it with another agent
    Run(OrchestrateRunArgs),
    /// Start the run of an epic, as the epic's Run button does
    RunEpic(OrchestrateRunEpicArgs),
    /// Stop the run of a card
    Stop(OrchestrateTaskArgs),
    /// Delete a card
    Rm(OrchestrateTaskArgs),
    /// Give a card to an agent, or take it away with --none
    Assign(OrchestrateAssignArgs),
    /// Send Backlog cards to Todo: one card, or the cards of an epic
    Send(OrchestrateSendArgs),
}

impl OrchestrateCommand {
    pub fn name(&self) -> &'static str {
        match self {
            OrchestrateCommand::Request(_) => "request",
            OrchestrateCommand::Status => "status",
            OrchestrateCommand::End => "end",
            OrchestrateCommand::Run(_) => "run",
            OrchestrateCommand::RunEpic(_) => "run-epic",
            OrchestrateCommand::Stop(_) => "stop",
            OrchestrateCommand::Rm(_) => "rm",
            OrchestrateCommand::Assign(_) => "assign",
            OrchestrateCommand::Send(_) => "send",
        }
    }
}

#[derive(Args, Debug)]
#[command(
    after_help = "Run it in a Claude Code or Codex chat you opened yourself. The request reaches the user's board as an urgent question that only the user can approve or deny; no code is typed anywhere. The command prints one event per line: requested first, then waiting every --heartbeat seconds, and last approved (exit 0), timeout or expired (exit 5), withdrawn (exit 6), denied (exit 7), or error. A request expires after 10 minutes. Asking again from the same chat returns the same request. A session the board started is refused with orchestrator_refused.\n\nExamples:\n  agboard --project demo orchestrate request\n  agboard --project demo orchestrate request --no-wait --json"
)]
pub struct OrchestrateRequestArgs {
    /// Seconds to wait, 1 to 600 (default 600); the request itself expires after 10 minutes
    #[arg(long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..=600))]
    pub timeout: Option<u64>,
    /// Seconds between waiting lines, 10 to 600
    #[arg(long, value_name = "SECONDS", default_value_t = 60, value_parser = clap::value_parser!(u64).range(10..=600))]
    pub heartbeat: u64,
    /// File the request and return at once, without waiting
    #[arg(long)]
    pub no_wait: bool,
}

const APPROVED_ONLY: &str = "Works only in a chat the user approved with orchestrate request. The server decides each action with the same checks as the board screen; settings, notifications, remote access, sleep, agent registration, and answers are never available to an orchestrator.";

#[derive(Args, Debug)]
#[command(after_help = APPROVED_ONLY)]
pub struct OrchestrateTaskArgs {
    /// The card's task ID
    pub task: i64,
}

#[derive(Args, Debug)]
#[command(
    after_help = "Works only in a chat the user approved with orchestrate request. A card that ran before resumes its saved session when the same agent runs it again. With --agent, another agent takes the card over: it starts a new session in the same worktree, with the earlier run logs in its first message. The agent needs the execution role and a tool; the board refuses it with the reason otherwise.\n\nThe cards of a planned epic run together in the epic's run, so a card of an epic other than BUG and ENHANCEMENT does not start alone: the board refuses it with epic_run_required and names the epic. --force runs it alone all the same, as an exception; use it only when the user explicitly asked for that card to run alone, never on a general go-ahead. A run started with --force, and every run that continues it, resumes without --force. The board's other checks, such as a run of the card or of its epic that is already going, still apply.\n\nExamples:\n  agboard --project demo orchestrate run 12\n  agboard --project demo orchestrate run 12 --agent A-2\n  agboard --project demo orchestrate run 12 --force"
)]
pub struct OrchestrateRunArgs {
    /// The card's task ID
    pub task: i64,
    /// Run the card with this agent (see agboard agent ls); its own agent without it
    #[arg(long, value_name = "AGENT")]
    pub agent: Option<String>,
    /// Run a card of a planned epic alone, outside the epic's run; only when the user explicitly asked for it
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Debug)]
#[command(
    after_help = "Works only in a chat the user approved with orchestrate request. It starts the epic's run as the epic's Run button on the board does, with the same checks: a run of the epic that is already going, a run that waits for an earlier version, an epic with nothing left to run, or cards with no agent that can run them are refused with the reason, and nothing changes. A stopped run continues in its saved session. Without --agent the run takes the agent its cards share.\n\nExamples:\n  agboard --project demo orchestrate run-epic PLAN\n  agboard --project demo orchestrate run-epic PLAN --agent A-2"
)]
pub struct OrchestrateRunEpicArgs {
    /// The epic's ID (EPIC-ID)
    pub epic: String,
    /// Run the epic with this agent (see agboard agent ls); the agent its cards share without it
    #[arg(long, value_name = "AGENT")]
    pub agent: Option<String>,
}

#[derive(Args, Debug)]
#[command(after_help = APPROVED_ONLY)]
pub struct OrchestrateAssignArgs {
    /// The card's task ID
    pub task: i64,
    /// The agent's ID (see agboard agent ls)
    #[arg(required_unless_present = "none", conflicts_with = "none")]
    pub agent: Option<String>,
    /// Take the agent away instead of giving one (not for a card in Doing)
    #[arg(long)]
    pub none: bool,
}

#[derive(Args, Debug)]
#[command(after_help = APPROVED_ONLY)]
pub struct OrchestrateSendArgs {
    /// The Backlog card to send; or use --epic
    #[arg(required_unless_present = "epic", conflicts_with = "epic")]
    pub task: Option<i64>,
    /// Send the Backlog cards of this epic (its EPIC-ID) instead
    #[arg(long, value_name = "EPIC")]
    pub epic: Option<String>,
    /// Confirm the warning about an open question
    #[arg(long)]
    pub ack: bool,
}
