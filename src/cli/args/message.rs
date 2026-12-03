//! `message`: questions agents ask people, and requests people send agents.

use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};

use super::enums::ActorArg;

#[derive(Args, Debug)]
pub struct MessageArgs {
    #[command(subcommand)]
    pub command: MessageCommand,
}

#[derive(Subcommand, Debug)]
pub enum MessageCommand {
    /// Ask the user questions and wait until every one is answered
    Ask(MessageAskArgs),
    /// Wait again for questions that are already asked
    Wait(MessageWaitArgs),
    /// Record a person's answer (from the chat or the command line)
    Answer(MessageAnswerArgs),
    /// List questions and requests
    Ls(MessageLsArgs),
    /// Show one question or request
    Show(MessageShowArgs),
    /// Withdraw a question (an agent) or a request (a person)
    Withdraw(MessageWithdrawArgs),
    /// Add questions to a task's questions
    Link(MessageLinkArgs),
    /// Remove questions from a task's questions
    Unlink(MessageLinkArgs),
    /// Send a request to the agents (a person)
    Send(MessageSendArgs),
    /// Accept a request, or the answer of a question (an agent)
    Accept(MessageAcceptArgs),
    /// Acknowledge a note sent to your card (an agent)
    Ack(MessageAckArgs),
}

impl MessageCommand {
    pub fn name(&self) -> &'static str {
        match self {
            MessageCommand::Ask(_) => "ask",
            MessageCommand::Wait(_) => "wait",
            MessageCommand::Answer(_) => "answer",
            MessageCommand::Ls(_) => "ls",
            MessageCommand::Show(_) => "show",
            MessageCommand::Withdraw(_) => "withdraw",
            MessageCommand::Link(_) => "link",
            MessageCommand::Unlink(_) => "unlink",
            MessageCommand::Send(_) => "send",
            MessageCommand::Accept(_) => "accept",
            MessageCommand::Ack(_) => "ack",
        }
    }
}

#[derive(Args, Debug)]
#[command(
    after_help = "Each question becomes its own message (Q-<n>). A decision needs 2 to 9 choices; the board adds the choice other (\"Other (write in the note)\") last to every question, so do not give the id other yourself. The command prints one event per line: registered first, then waiting every --heartbeat seconds, and last answered (exit 0), timeout (exit 5), withdrawn (exit 6), or error. With --json each line is JSON. A wait starts the local server in the background when none runs; --no-wait needs no server. A plain --no-wait posts a notice (kind notice): you decided and kept going, no card waits for it, its choices are ok (Got it, always first), and optionally redo and stop. Use --no-wait --kind decision to ask now and wait later with message wait.\n\nExamples:\n  agboard --project demo message ask --actor ai --task 12 --questions-json '{\"questions\":[{\"body\":\"Which plan?\",\"choices\":[{\"id\":\"a\",\"label\":\"Plan A\"},{\"id\":\"b\",\"label\":\"Plan B\"}]}]}' --json\n  cat questions.json | agboard --project demo message ask --actor ai --questions-json - --timeout none --json\n  agboard --project demo message ask --actor ai --task 12 --questions-json - --no-wait"
)]
pub struct MessageAskArgs {
    /// Who asks: only an agent
    #[arg(long, value_enum, required = true)]
    pub actor: ActorArg,
    /// The questions as JSON: {"questions":[{"body","choices","recommendedChoiceId","tasks","images"}]}; images lists image file paths (PNG, JPEG, WebP, GIF; up to 20, 50 MiB in all) stored with the question and shown by writing ![](attachments/NAME) in the body. Use - to read standard input
    #[arg(long, value_name = "JSON", required = true)]
    pub questions_json: String,
    /// A task that waits on every question; repeat for more tasks
    #[arg(long = "task", value_name = "ID")]
    pub tasks: Vec<i64>,
    /// Seconds to wait, 1 to 86400, or none to wait without a limit (default 600)
    #[arg(long, value_name = "SECONDS")]
    pub timeout: Option<String>,
    /// Seconds between waiting lines, 10 to 600
    #[arg(long, value_name = "SECONDS", default_value_t = 60, value_parser = clap::value_parser!(u64).range(10..=600))]
    pub heartbeat: u64,
    /// Ask and return at once, without waiting. Without --kind this posts a notice: you decided and kept going, so nothing waits for an answer
    #[arg(long)]
    pub no_wait: bool,
    /// decision: the work waits for the answer (the default when you wait). notice: you decided and kept going; the person is told, no card waits, and it closes by itself after 7 days (the default with --no-wait, and needs it). Use --no-wait --kind decision to ask now and wait later with message wait
    #[arg(long, value_enum)]
    pub kind: Option<QuestionKindArg>,
    /// In sleep mode, do not hold the questions: ask the user now. Use it only before an irreversible action, before an action with external effects, or when work is truly blocked. Needs --reason
    #[arg(long)]
    pub urgent: bool,
    /// Why the question cannot wait (shown to the user with the question); needs --urgent
    #[arg(long, value_name = "TEXT")]
    pub reason: Option<String>,
}

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  agboard --project demo message wait Q-3 Q-4 --json\n  agboard --project demo message wait Q-3 --timeout none"
)]
pub struct MessageWaitArgs {
    /// The questions that message ask registered
    #[arg(required = true, value_name = "Q-ID")]
    pub ids: Vec<String>,
    /// Seconds to wait, 1 to 86400, or none to wait without a limit (default 600)
    #[arg(long, value_name = "SECONDS")]
    pub timeout: Option<String>,
    /// Seconds between waiting lines, 10 to 600
    #[arg(long, value_name = "SECONDS", default_value_t = 60, value_parser = clap::value_parser!(u64).range(10..=600))]
    pub heartbeat: u64,
}

/// Whether a question waits for an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum QuestionKindArg {
    Decision,
    Notice,
}

/// Only a person acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum HumanActorArg {
    Human,
}

/// Only an agent acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum AiActorArg {
    Ai,
}

/// Where the person gave the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum AnswerViaArg {
    Chat,
    Cli,
}

#[derive(Args, Debug)]
#[command(
    after_help = "The first recorded answer of a question is final: answering it again fails with question_answered (exit 1) and prints the recorded answer. Every answer needs --choice. When the person's answer in the chat matches none of the choices, record it as --choice other with the answer in --text: the choice other needs a note, and on any other choice the note is optional.\n\nExamples:\n  agboard --project demo message answer Q-12 --actor human --via chat --choice a\n  agboard --project demo message answer Q-13 --actor human --via chat --choice other --text \"Use the smaller plan.\"\n  agboard --project demo message answer Q-14 --actor human --via chat --choice b --text \"Like this.\" --image sketch.png"
)]
pub struct MessageAnswerArgs {
    /// The question to answer
    pub id: String,
    /// Who answers: only a person
    #[arg(long, value_enum, required = true)]
    pub actor: HumanActorArg,
    /// Where the person answered
    #[arg(long, value_enum, required = true)]
    pub via: AnswerViaArg,
    /// The chosen option (its ID); every answer needs one, and other needs --text
    #[arg(long, value_name = "CHOICE_ID")]
    pub choice: Option<String>,
    /// A note with the answer; required with --choice other
    #[arg(long, value_name = "TEXT", group = "text_source")]
    pub text: Option<String>,
    /// Read the written answer from a UTF-8 file
    #[arg(long, value_name = "PATH", group = "text_source")]
    pub text_file: Option<PathBuf>,
    /// An image to attach to the answer (PNG, JPEG, WebP, or GIF; up to 20, 50 MiB in all); repeat for more
    #[arg(long = "image", value_name = "PATH")]
    pub images: Vec<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum MessageStatusArg {
    Open,
    /// Answered questions and accepted requests
    Closed,
    Withdrawn,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum MessageTypeArg {
    Question,
    Request,
}

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  agboard --project demo message ls\n  agboard --project demo message ls --type request --status all --json\n  agboard --project demo message ls --task 12 --json"
)]
pub struct MessageLsArgs {
    /// Which messages to list
    #[arg(long, value_enum, default_value = "open")]
    pub status: MessageStatusArg,
    /// Only questions or only requests
    #[arg(long = "type", value_enum)]
    pub kind: Option<MessageTypeArg>,
    /// Only the questions this task refers to
    #[arg(long, value_name = "ID")]
    pub task: Option<i64>,
}

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  agboard --project demo message show Q-12\n  agboard --project demo message show Q-13 --json"
)]
pub struct MessageShowArgs {
    /// A message ID (Q-12)
    pub id: String,
}

#[derive(Args, Debug)]
#[command(
    after_help = "An agent withdraws a question and a person withdraws a request. A message that has its reply cannot be withdrawn.\n\nExamples:\n  agboard --project demo message withdraw Q-12 --actor ai\n  agboard --project demo message withdraw Q-13 --actor human"
)]
pub struct MessageWithdrawArgs {
    /// The message to withdraw
    pub id: String,
    /// Who withdraws it
    #[arg(long, value_enum, required = true)]
    pub actor: ActorArg,
}

#[derive(Args, Debug)]
#[command(
    after_help = "An agent cannot change a Done, draft, or archived task.\n\nExamples:\n  agboard --project demo message link Q-12 Q-13 --task 14\n  agboard --project demo message unlink Q-12 --task 14"
)]
pub struct MessageLinkArgs {
    /// The questions
    #[arg(required = true, value_name = "Q-ID")]
    pub ids: Vec<String>,
    /// The task whose questions change
    #[arg(long, value_name = "ID", required = true)]
    pub task: i64,
    /// Who makes the change (default ai)
    #[arg(long, value_enum, default_value = "ai")]
    pub actor: ActorArg,
}

#[derive(Args, Debug)]
#[command(
    after_help = "The images are stored under the request's attachments/ folder; write ![](attachments/NAME) in the text to show one. With --plan the board starts planning and accepts the request. With --task the request is a note in that card's inbox; an archived card, or a Done card with no session running, is refused with note_target_closed.\n\nExamples:\n  agboard --project demo message send --actor human --plan --text \"Add a reset link to the login page.\"\n  agboard --project demo message send --actor human --plan --agent A-2 --text-file request.md --image login.png --json\n  agboard --project demo message send --actor human --task 12 --text \"Use the new endpoint.\" --json"
)]
pub struct MessageSendArgs {
    /// Who sends: only a person
    #[arg(long, value_enum, required = true)]
    pub actor: HumanActorArg,
    /// The request as Markdown text
    #[arg(
        long,
        value_name = "TEXT",
        group = "text_source",
        required_unless_present = "text_file"
    )]
    pub text: Option<String>,
    /// Read the request from a UTF-8 file
    #[arg(long, value_name = "PATH", group = "text_source")]
    pub text_file: Option<PathBuf>,
    /// An image to attach (PNG, JPEG, WebP, or GIF); repeat for more
    #[arg(long = "image", value_name = "PATH")]
    pub images: Vec<PathBuf>,
    /// Start a planning session for the request
    #[arg(long, conflicts_with = "task")]
    pub plan: bool,
    /// With --plan: plan with this agent instead of the first agent with the planning role
    #[arg(long, value_name = "A-n")]
    pub agent: Option<String>,
    /// Send the request as a note to this card's inbox (a card that is not Done)
    #[arg(long = "task", value_name = "ID")]
    pub task: Option<i64>,
}

#[derive(Args, Debug)]
#[command(
    after_help = "Accepting a request takes it, so two agents never take the same request: accepting again fails with request_accepted (exit 1). Accepting an answered question records that its answer was taken in, so it leaves the progress table and the hook; message ask and message wait do this for the answers they return.\n\nExamples:\n  agboard --project demo message accept Q-14 --actor ai"
)]
pub struct MessageAcceptArgs {
    /// The request, or the answered question, to accept
    pub id: String,
    /// Who accepts: only an agent
    #[arg(long, value_enum, required = true)]
    pub actor: AiActorArg,
}

#[derive(Args, Debug)]
#[command(
    after_help = "A note is a request a person sent to your card with message send --task. Acknowledge it once you have read it: the note becomes acknowledged and one line is written to the card's history. Only the agent the card is assigned to can acknowledge; another agent fails with not_assignee (exit 1). A card that is not an AI card in Doing, or a request with no target card, is refused with invalid_value (exit 2); acknowledging again changes nothing.\n\nExamples:\n  agboard --project demo message ack Q-14 --actor ai"
)]
pub struct MessageAckArgs {
    /// The note to acknowledge
    pub id: String,
    /// Who acknowledges: only an agent
    #[arg(long, value_enum, required = true)]
    pub actor: AiActorArg,
}
