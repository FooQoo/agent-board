//! `agboard acp claude`: Claude Code as an ACP agent. It runs `claude -p --input-format
//! stream-json --output-format stream-json` (JSON lines, the interface the CLI itself offers)
//! and speaks ACP to the board.
//!
//! Permissions. The CLI runs with `--permission-prompt-tool stdio`: a tool it would ask
//! about arrives as a `can_use_tool` control request, which goes on to the client as
//! `session/request_permission`, and the client's decision is the `control_response`. A
//! session that runs in the OS sandbox (`execution::claude_policy`) is not asked about the
//! commands the sandbox contains. A planning session starts in `plan` mode, an execution
//! session in `acceptEdits` with the sandbox settings of the board's policy; a session that
//! started in `plan` cannot leave it, because it has no sandbox settings. The board decides
//! those settings once for the launch, from the same reading of the policy file it judges the
//! session's requests by, and passes them in `LAUNCH_VARIABLE`.
//!
//! The session id of a new session is chosen here (`--session-id`), because the CLI says
//! its own only once the first message is in. A resumed session keeps its id.

#[cfg(test)]
mod auth_tests;
#[cfg(test)]
mod deny_tests;
#[cfg(test)]
mod e2e;
mod items;
#[cfg(test)]
mod tests;
mod usage;

use std::collections::HashMap;

use serde_json::{Value, json};

use super::bridge::Launch;
use super::server::{Adapter, Prepared};
use super::translate::{Ask, Event, Failure, Open, Step, Translator, TurnEnd, known_mode};
use crate::system::permissions;

/// The variable that carries the flags the board decided for an execution session's start, a
/// JSON array of strings: `--settings` with the sandbox settings, or the fallback's
/// `--allowedTools` and settings (`permissions::Launch::args`). An agent started without it
/// (not by the board) reads the policy file itself.
pub(crate) const LAUNCH_VARIABLE: &str = crate::env_name!("ACP_CLAUDE_LAUNCH");

/// The flags of an execution session's start: the board's in `value` (the variable's content),
/// else the policy's own for `cwd`.
fn launch_args(value: Option<&str>, cwd: &std::path::Path) -> Vec<String> {
    value
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_else(|| permissions::launch_for(cwd).args())
}

pub static ADAPTER: Adapter = Adapter {
    name: "agboard-acp-claude",
    prepare,
};

/// A random version 4 UUID, which is what `--session-id` takes.
fn new_session_id() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| format!("no session id: {e}"))?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

fn prepare(open: &Open) -> Result<Prepared, String> {
    let session = match &open.resume {
        Some(id) => id.clone(),
        None => new_session_id()?,
    };
    let mut args: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--permission-prompt-tool",
        "stdio",
    ]
    .map(Into::into)
    .to_vec();
    args.extend(match &open.resume {
        Some(id) => ["--resume".to_owned(), id.clone()],
        None => ["--session-id".to_owned(), session.clone()],
    });
    if open.mode == "acceptEdits" {
        // Before `--permission-mode`: `--allowedTools` (the fallback) is variadic.
        let board = std::env::var(LAUNCH_VARIABLE).ok();
        args.extend(launch_args(board.as_deref(), &open.cwd));
    }
    args.extend(["--permission-mode".to_owned(), open.mode.clone()]);
    let launch = Launch {
        program: std::env::var(crate::env_name!("CLAUDE_PATH"))
            .ok()
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| "claude".to_owned()),
        args,
        env: Vec::new(),
        cwd: open.cwd.clone(),
    };
    let claude = Claude {
        session,
        planning: open.mode == "plan",
        mode: open.mode.clone(),
        ..Claude::default()
    };
    Ok((launch, Box::new(claude)))
}

#[derive(Default)]
struct Claude {
    session: String,
    mode: String,
    /// The session started in `plan` mode, without the sandbox settings.
    planning: bool,
    turn: bool,
    cancelling: bool,
    /// The CLI reported its usage limit as hit, and until when.
    limited: bool,
    reset: Option<i64>,
    /// A message of the turn carried `authentication_failed`: the CLI is not signed in.
    unauthenticated: bool,
    /// The input of each permission request that waits, by the id of the request.
    asks: HashMap<String, Value>,
    next_id: u64,
    usage: usage::Usage,
}

impl Claude {
    fn control(&mut self, request: Value) -> String {
        self.next_id += 1;
        items::control(&format!("agboard-{}", self.next_id), request)
    }

    fn end(&mut self, line: &Value) -> TurnEnd {
        self.turn = false;
        self.asks.clear();
        let limited = std::mem::take(&mut self.limited);
        let unauthenticated = std::mem::take(&mut self.unauthenticated);
        if std::mem::take(&mut self.cancelling) {
            return TurnEnd::Stopped("cancelled");
        }
        // A rejected `rate_limit_event` is a usage limit whether or not the result says error.
        if line["is_error"].as_bool().unwrap_or(false) || limited {
            let mut failure = Failure::new(line["result"].as_str().unwrap_or("the turn failed"));
            failure.rate_limit = limited;
            failure.auth_required |= unauthenticated;
            failure.resets_at = self.reset.filter(|_| limited);
            return TurnEnd::Failed(failure);
        }
        match line["subtype"].as_str() {
            Some("error_max_turns") => TurnEnd::Stopped("max_turn_requests"),
            _ => TurnEnd::Stopped("end_turn"),
        }
    }

    fn permission(&mut self, line: &Value) -> Option<Event> {
        let request = &line["request"];
        if request["subtype"] != "can_use_tool" {
            return None;
        }
        let id = line["request_id"].as_str()?.to_owned();
        self.asks.insert(id.clone(), request["input"].clone());
        let tool = request["tool_name"].as_str().unwrap_or("tool");
        let tool_call =
            items::tool_call(&request["tool_use_id"], tool, &request["input"], "pending");
        Some(Event::Ask(Ask { id, tool_call }))
    }
}

impl Translator for Claude {
    fn start(&mut self, _open: &Open) -> Step {
        Step {
            events: vec![Event::Opened(self.session.clone())],
            write: Vec::new(),
        }
    }

    fn on_line(&mut self, line: &Value) -> Step {
        let mut step = Step::default();
        match line["type"].as_str() {
            Some("assistant" | "user") => {
                self.unauthenticated |= line["error"] == "authentication_failed";
                if line["type"] == "assistant" {
                    self.usage.assistant(line);
                }
                step.events = items::message_updates(line)
                    .into_iter()
                    .map(Event::Update)
                    .collect();
            }
            Some("control_request") => step.events.extend(self.permission(line)),
            Some("system") if line["subtype"] == "background_tasks_changed" => {
                // The board keeps the session open while a task (a CI watcher, a dev server)
                // runs; it reads the count from this note.
                let count = line["tasks"].as_array().map_or(0, Vec::len);
                step.events.push(Event::Update(json!({
                    "sessionUpdate": "agent_thought_chunk",
                    "content": {"type": "text", "text": ""},
                    "_meta": {"board": {"backgroundTasks": count}},
                })));
            }
            Some("rate_limit_event") => {
                let info = &line["rate_limit_info"];
                if info["status"] == "rejected" {
                    self.limited = true;
                    self.reset = info["resetsAt"].as_i64().filter(|t| *t > 0);
                }
            }
            Some("result") => {
                step.events.extend(self.usage.result(line));
                step.events.push(Event::TurnEnd(self.end(line)));
            }
            _ => {}
        }
        step
    }

    fn prompt(&mut self, text: &str) -> Vec<String> {
        self.turn = true;
        vec![items::user_line(text)]
    }

    fn cancel(&mut self) -> Vec<String> {
        if !self.turn {
            return Vec::new();
        }
        self.cancelling = true;
        // What waits for a decision would hold the turn: refuse it, then interrupt.
        let mut lines: Vec<String> = std::mem::take(&mut self.asks)
            .into_iter()
            .map(|(id, input)| items::permission_answer(&id, &input, false, None))
            .collect();
        lines.push(self.control(json!({"subtype": "interrupt"})));
        lines
    }

    fn steer(&mut self, text: &str) -> Option<(u64, Vec<String>)> {
        // A message that arrives mid-turn joins that turn: the CLI takes it without an answer.
        self.turn.then(|| (0, vec![items::user_line(text)]))
    }

    fn answer(&mut self, ask: &str, allow: bool, reason: Option<&str>) -> Vec<String> {
        match self.asks.remove(ask) {
            Some(input) => vec![items::permission_answer(ask, &input, allow, reason)],
            None => Vec::new(),
        }
    }

    fn set_mode(&mut self, mode: &str) -> Result<Vec<String>, String> {
        if !known_mode(mode) {
            return Err(format!("unknown mode `{mode}`"));
        }
        if self.planning && mode != "plan" {
            return Err("a planning session has no sandbox settings and stays in plan mode".into());
        }
        if mode == self.mode {
            return Ok(Vec::new());
        }
        self.mode = mode.to_owned();
        Ok(vec![self.control(
            json!({"subtype": "set_permission_mode", "mode": mode}),
        )])
    }
}
