//! The contract between the ACP server and one provider. A provider is a `Translator`: a
//! plain state machine that turns the lines its CLI prints into ACP events and the ACP
//! requests into the lines its CLI reads. It never touches a process or a socket, so each
//! one is tested against the lines the CLI really printed.

use std::path::PathBuf;

use serde_json::Value;

pub use crate::system::runs::usage::Tokens;

/// What a session is opened with.
#[derive(Clone, Debug)]
pub struct Open {
    pub cwd: PathBuf,
    /// The native session id to resume, when there is one.
    pub resume: Option<String>,
    /// The mode the session starts in (`plan` or `acceptEdits`).
    pub mode: String,
}

/// A tool the agent wants to use and needs a decision for. The server forwards it to the
/// client as `session/request_permission`; the adapter never decides.
#[derive(Debug, PartialEq)]
pub struct Ask {
    /// Names the CLI's request; comes back in `Translator::answer`.
    pub id: String,
    /// The ACP `toolCall` of the request.
    pub tool_call: Value,
}

/// Why a turn did not finish its work.
#[derive(Debug, PartialEq)]
pub struct Failure {
    pub message: String,
    /// The provider's usage limit was hit.
    pub rate_limit: bool,
    /// When the limit lifts, in seconds, when the provider said.
    pub resets_at: Option<i64>,
    /// The CLI is not signed in: the client is told "authentication required" (`-32000`), and
    /// does not retry.
    pub auth_required: bool,
}

impl Failure {
    /// A failed turn. A message that asks the user to sign in marks it `auth_required`.
    pub fn new(message: impl Into<String>) -> Self {
        let message = message.into();
        Self {
            auth_required: asks_to_sign_in(&message),
            message,
            rate_limit: false,
            resets_at: None,
        }
    }
}

/// Whether a message of a CLI says the user is not signed in: the words of Claude Code
/// (`Please run /login`, `Invalid API key`), of Codex (`Please log in`, `401 Unauthorized`), and
/// the plain ones. The CLIs have no field for it in every place, so the text is read too.
pub fn asks_to_sign_in(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    [
        "/login",
        "not logged in",
        "please log in",
        "please login",
        "log in again",
        "sign in",
        "invalid api key",
        "authentication_failed",
        "authentication failed",
        "authentication required",
        "unauthorized",
        "token expired",
        "expired token",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase))
}

#[derive(Debug, PartialEq)]
pub enum TurnEnd {
    /// The ACP `stopReason`: `end_turn`, `cancelled`, `max_tokens`, `refusal`.
    Stopped(&'static str),
    Failed(Failure),
}

#[derive(Debug, PartialEq)]
pub enum Event {
    /// The session is open, under this id.
    Opened(String),
    OpenFailed(String),
    /// The body of a `session/update`.
    Update(Value),
    Ask(Ask),
    /// The CLI answered a steering request made with `Translator::steer`.
    SteerDone {
        id: u64,
        ok: bool,
    },
    /// The usage of the turn that ends next, sent with its end (`usage` of the reply, or the
    /// error's `data.usage`). Subagents count with the turn they ran in.
    TurnUsage(Tokens),
    TurnEnd(TurnEnd),
}

/// What one line of the CLI's output leads to.
#[derive(Debug, Default, PartialEq)]
pub struct Step {
    pub events: Vec<Event>,
    /// Lines for the CLI's input.
    pub write: Vec<String>,
}

pub trait Translator: Send {
    /// What happens once the CLI runs: its first lines, and the session opening when the id
    /// is known already.
    fn start(&mut self, open: &Open) -> Step;

    fn on_line(&mut self, line: &Value) -> Step;

    /// Start a turn with `text`.
    fn prompt(&mut self, text: &str) -> Vec<String>;

    /// Interrupt the running turn; the session stays.
    fn cancel(&mut self) -> Vec<String>;

    /// Add `text` to the running turn: the id the answer will carry (`Event::SteerDone`, or
    /// 0 when the CLI takes it without one) and the lines. `None` when no turn runs.
    fn steer(&mut self, text: &str) -> Option<(u64, Vec<String>)>;

    /// The decision for the request `ask`. A denial carries the client's `reason` when it gave
    /// one, for a CLI that passes a message back to its model with the denial.
    fn answer(&mut self, ask: &str, allow: bool, reason: Option<&str>) -> Vec<String>;

    /// Whether the session opens only once the CLI has found it: then a successful resume says
    /// the saved id exists, and the reply to the resume names it for the board.
    fn resume_confirms(&self) -> bool {
        false
    }

    /// Change the mode of the session (`plan` or `acceptEdits`).
    fn set_mode(&mut self, mode: &str) -> Result<Vec<String>, String>;
}

/// The modes every agent offers, as the `modes` of a session response.
pub fn modes(current: &str) -> Value {
    serde_json::json!({
        "currentModeId": current,
        "availableModes": [
            {"id": "acceptEdits", "name": "Accept edits"},
            {"id": "plan", "name": "Plan"},
        ],
    })
}

/// Whether `mode` is one the agents offer.
pub fn known_mode(mode: &str) -> bool {
    matches!(mode, "plan" | "acceptEdits")
}
