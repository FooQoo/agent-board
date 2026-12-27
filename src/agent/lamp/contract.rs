//! What the board asks of an agent. Every agent speaks its own hook language; an
//! [`Agent`] translates it into the signals below, and everything after that is
//! the same for all of them.
//!
//! A signal belongs here only if every supported agent can tell it, so that a
//! card means the same whichever agent it comes from. An agent that knows more
//! picks the nearest signal. To add an agent: implement the trait, list it in
//! [`ALL`](super::ALL), and give the contract test at the end of `mod.rs` a
//! sample of each signal.

use serde_json::Value;

use crate::domain::lamp::{Event, Reason, State, Subagent, SubagentStatus};

pub(super) trait Agent: Sync {
    /// The name in `agboard lamp hook --agent <name>`.
    fn name(&self) -> &'static str;

    /// What cards call it, as `source`.
    fn source(&self) -> &'static str;

    /// Translates one hook payload. None when it says nothing about a chat.
    fn read(&self, payload: &Value) -> Option<Reading>;

    /// The chat's name. May take a moment, so it is asked for only now and then.
    fn title(&self, payload: &Value) -> Option<String>;
}

/// What one hook payload says. It has no room for prompts, answers, commands, or
/// other tool input, so none can reach the board.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Reading {
    /// The chat. Its subagents carry the same one.
    pub session: String,
    /// The folder the chat works in, as a path.
    pub folder: String,
    /// The subagent it happened in, if not in the chat itself.
    pub inside: Option<String>,
    pub signal: Signal,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Signal {
    /// A chat began or was opened again. It makes no card yet.
    Opened,
    /// The person sent a request.
    Asked,
    /// Goes on between tools.
    Thinking,
    UsesTool(String),
    /// Waits for the person to allow something; the tool, when it is known.
    NeedsPermission(Option<String>),
    /// Waits for the person to answer or decide.
    NeedsReply,
    Finished,
    Interrupted,
    Closed,
    SubagentStarted {
        id: String,
        kind: String,
    },
    SubagentStopped {
        id: String,
        kind: String,
    },
}

impl Signal {
    /// The agent waits for these hooks, so they must not wait for a server to start.
    pub fn must_be_quick(&self) -> bool {
        matches!(self, Signal::Interrupted | Signal::Closed)
    }

    /// Frequent signals do without the chat's name; the board remembers it.
    fn is_frequent(&self) -> bool {
        matches!(
            self,
            Signal::Thinking
                | Signal::UsesTool(_)
                | Signal::SubagentStarted { .. }
                | Signal::SubagentStopped { .. }
        )
    }
}

/// The event the board receives for a reading, the same way for every agent.
pub(super) fn event(
    agent: &dyn Agent,
    reading: &Reading,
    payload: &Value,
    at: u64,
) -> Option<Event> {
    let subagent = |id: &str, kind: &str, status| Subagent {
        id: id.to_owned(),
        kind: kind.to_owned(),
        status,
    };
    let mut event = Event {
        source: agent.source().into(),
        session: reading.session.clone(),
        project: Some(folder_name(&reading.folder)),
        agent: reading.inside.clone(),
        at: Some(at),
        ..Event::default()
    };
    let (state, reason, detail) = match &reading.signal {
        Signal::Opened => return None,
        Signal::SubagentStarted { id, kind } => {
            event.subagent = Some(subagent(id, kind, SubagentStatus::Running));
            return Some(event);
        }
        Signal::SubagentStopped { id, kind } => {
            event.subagent = Some(subagent(id, kind, SubagentStatus::Stopped));
            return Some(event);
        }
        Signal::Asked | Signal::Thinking => (State::Working, Some(Reason::Thinking), None),
        Signal::UsesTool(tool) => (State::Working, Some(Reason::Tool), Some(tool_name(tool))),
        // Without the tool, the board keeps what it knows from the call before.
        Signal::NeedsPermission(None) => (State::Waiting, None, None),
        Signal::NeedsPermission(Some(tool)) => (
            State::Waiting,
            Some(Reason::Permission),
            Some(tool_name(tool)),
        ),
        Signal::NeedsReply => (State::Waiting, Some(Reason::Reply), None),
        Signal::Finished => (State::Done, None, None),
        Signal::Interrupted => (State::Done, Some(Reason::Interrupted), None),
        Signal::Closed => (State::Ended, None, None),
    };
    event.state = Some(state);
    event.reason = reason;
    event.detail = detail;
    if !reading.signal.is_frequent() {
        event.title = agent.title(payload);
    }
    Some(event)
}

/// A tool's name; for an MCP tool, its server.
fn tool_name(name: &str) -> String {
    match name.strip_prefix("mcp__") {
        Some(rest) => format!("MCP {}", rest.split("__").next().unwrap_or_default()),
        None => name.to_owned(),
    }
}

/// The folder's name. A Claude Code worktree counts as its repository.
fn folder_name(path: &str) -> String {
    let path = path.replace('\\', "/");
    let repository = path.split("/.claude/worktrees/").next().unwrap_or_default();
    let name = repository.rsplit('/').find(|part| !part.is_empty());
    name.unwrap_or("unknown").to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_named_by_their_last_part() {
        for (path, name) in [
            ("/x/dev/app", "app"),
            ("/x/dev/app/", "app"),
            ("/x/app/.claude/worktrees/feature/src", "app"),
            ("C:\\dev\\app", "app"),
            ("/x/日本語", "日本語"),
            ("/", "unknown"),
            ("", "unknown"),
        ] {
            assert_eq!(folder_name(path), name, "{path}");
        }
    }

    #[test]
    fn mcp_tools_are_named_by_their_server() {
        assert_eq!(tool_name("mcp__pencil__execute"), "MCP pencil");
        assert_eq!(tool_name("Bash"), "Bash");
    }
}
