//! `agboard acp codex`: Codex as an ACP agent. It speaks `codex app-server --listen stdio://` to
//! Codex (JSON-RPC lines, the interface the CLI itself offers) and ACP to the board.
//!
//! The thread runs with the approval policy `on-request`: whatever the sandbox would not allow
//! comes to us as `item/commandExecution/requestApproval` or `item/fileChange/requestApproval`,
//! and goes on to the client as `session/request_permission`. The reply is `accept` or
//! `decline`, as the client decided. A planning session runs in the `read-only` sandbox, an
//! execution session in `workspace-write` with the git folders of a linked worktree writable
//! (`worktree::sandbox`).

#[cfg(test)]
mod auth_tests;
#[cfg(test)]
mod control_tests;
#[cfg(test)]
mod e2e;
mod items;
#[cfg(test)]
mod launch_tests;
#[cfg(test)]
mod subagent_tests;
#[cfg(test)]
mod tests;
mod usage;

use std::collections::HashMap;

use serde_json::{Value, json};

use super::bridge::Launch;
use super::server::{Adapter, Prepared};
use super::translate::{Ask, Event, Failure, Open, Step, Translator, TurnEnd, known_mode};
use crate::system::worktree::sandbox::{git_writable_roots, writable_roots_override};

pub static ADAPTER: Adapter = Adapter {
    name: "agboard-acp-codex",
    prepare,
};

/// The variable that carries the `codex -c` flags the board decided for the launch, a JSON
/// array of strings: the network of an execution session and the subagent setting. The agent
/// puts them before `app-server`, as the hand-written driver put them on its own command line.
pub(crate) const FLAGS_VARIABLE: &str = crate::env_name!("ACP_CODEX_FLAGS");

/// The flags in `value` (the variable's content); none when it is unset or not a list of strings.
fn flags_of(value: Option<&str>) -> Vec<String> {
    value
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default()
}

/// The arguments of `codex` for a session: the board's flags, the git folders a linked worktree
/// commits to (an execution session only), and the app-server on stdio.
fn arguments(open: &Open, flags: Option<&str>) -> Vec<String> {
    let mut args = flags_of(flags);
    let roots = git_writable_roots(&open.cwd);
    if !roots.is_empty() && open.mode != "plan" {
        args.extend(["-c".to_owned(), writable_roots_override(&roots)]);
    }
    args.extend(["app-server".into(), "--listen".into(), "stdio://".into()]);
    args
}

fn prepare(open: &Open) -> Result<Prepared, String> {
    let args = arguments(open, std::env::var(FLAGS_VARIABLE).ok().as_deref());
    let launch = Launch {
        program: std::env::var(crate::env_name!("CODEX_PATH"))
            .ok()
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| "codex".to_owned()),
        args,
        env: Vec::new(),
        cwd: open.cwd.clone(),
    };
    Ok((launch, Box::new(Codex::default())))
}

#[derive(Debug)]
enum Pending {
    Initialize,
    Thread,
    Turn,
    Steer(u64),
    Interrupt,
}

#[derive(Default)]
struct Codex {
    next_id: u64,
    pending: HashMap<u64, Pending>,
    open: Option<Open>,
    thread: Option<String>,
    turn: Option<String>,
    /// The mode of the next turns (`plan` is read-only).
    mode: String,
    /// The client changed the mode after the thread was opened: the next turns say which
    /// sandbox they run in. Until then the thread's own sandbox applies as it is.
    mode_switched: bool,
    /// A cancel that arrived before the turn had an id.
    interrupt_wanted: bool,
    /// The CLI's own ids of the approval requests we forwarded, by the id we gave them.
    asks: HashMap<String, Value>,
    ask_seq: u64,
    reset: Option<i64>,
    usage: usage::Usage,
}

impl Codex {
    fn request(&mut self, method: &str, params: Value, kind: Pending) -> String {
        self.next_id += 1;
        self.pending.insert(self.next_id, kind);
        json!({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params})
            .to_string()
    }

    fn sandbox(&self) -> &'static str {
        if self.mode == "plan" {
            "read-only"
        } else {
            "workspace-write"
        }
    }

    fn interrupt(&mut self) -> Vec<String> {
        match (&self.thread, &self.turn) {
            (Some(thread), Some(turn)) => {
                let params = json!({"threadId": thread, "turnId": turn});
                vec![self.request("turn/interrupt", params, Pending::Interrupt)]
            }
            _ => {
                self.interrupt_wanted = true;
                Vec::new()
            }
        }
    }

    fn open_thread(&mut self) -> Vec<String> {
        let Some(open) = self.open.clone() else {
            return Vec::new();
        };
        let mut params = json!({
            "cwd": open.cwd,
            "sandbox": self.sandbox(),
            "approvalPolicy": "on-request",
        });
        let method = match open.resume {
            Some(id) => {
                params["threadId"] = json!(id);
                "thread/resume"
            }
            None => "thread/start",
        };
        vec![
            json!({"jsonrpc": "2.0", "method": "initialized"}).to_string(),
            self.request(method, params, Pending::Thread),
        ]
    }

    fn reply(&mut self, id: u64, line: &Value) -> Step {
        let mut step = Step::default();
        let error = line["error"]["message"].as_str();
        match self.pending.remove(&id) {
            Some(Pending::Initialize) => match error {
                Some(message) => step.events.push(Event::OpenFailed(message.to_owned())),
                None => step.write = self.open_thread(),
            },
            Some(Pending::Thread) => match (line["result"]["thread"]["id"].as_str(), error) {
                (Some(thread), None) => {
                    self.thread = Some(thread.to_owned());
                    step.events.push(Event::Opened(thread.to_owned()));
                }
                (_, message) => step.events.push(Event::OpenFailed(
                    message
                        .unwrap_or("Codex did not open the thread")
                        .to_owned(),
                )),
            },
            Some(Pending::Turn) => match error {
                Some(message) => {
                    step.events.extend(self.usage.turn_ended());
                    step.events
                        .push(Event::TurnEnd(TurnEnd::Failed(Failure::new(message))));
                }
                None => {
                    if let Some(turn) = line["result"]["turn"]["id"].as_str() {
                        step.write = self.started(turn);
                    }
                }
            },
            Some(Pending::Steer(steer)) => step.events.push(Event::SteerDone {
                id: steer,
                ok: error.is_none(),
            }),
            Some(Pending::Interrupt) | None => {}
        }
        step
    }

    /// The turn has an id: a cancel that was waiting for it goes out now.
    fn started(&mut self, turn: &str) -> Vec<String> {
        self.turn = Some(turn.to_owned());
        if std::mem::take(&mut self.interrupt_wanted) {
            return self.interrupt();
        }
        Vec::new()
    }

    /// A request of the CLI: an approval to forward, or something we do not take part in.
    fn server_request(&mut self, id: &Value, method: &str, params: &Value) -> Step {
        let tool_call = match method {
            "item/commandExecution/requestApproval" => items::command_ask(params),
            "item/fileChange/requestApproval" => items::file_change_ask(params),
            // A request for more permissions than the sandbox has (the network, a folder) is
            // answered with nothing granted: the board does not widen a sandbox.
            "item/permissions/requestApproval" => {
                let line = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {"permissions": {}, "scope": "turn"},
                });
                return Step {
                    write: vec![line.to_string()],
                    ..Step::default()
                };
            }
            _ => {
                let error = json!({"code": -32601, "message": "not supported by this client"});
                let line = json!({"jsonrpc": "2.0", "id": id, "error": error});
                return Step {
                    write: vec![line.to_string()],
                    ..Step::default()
                };
            }
        };
        self.ask_seq += 1;
        let ask = format!("ask-{}", self.ask_seq);
        self.asks.insert(ask.clone(), id.clone());
        Step {
            events: vec![Event::Ask(Ask { id: ask, tool_call })],
            write: Vec::new(),
        }
    }

    /// Whether an event belongs to the session's own thread and turn rather than to a
    /// subagent's. A subagent runs on a thread of its own, and its turns carry the parent's
    /// turn as their `rootTurnId`; only the parent's events are the session's: a subagent's
    /// `turn/completed` must not end the prompt, and its messages are not the session's last
    /// message.
    fn of_parent(&self, params: &Value) -> bool {
        let turn = &params["turn"];
        if let (Some(id), Some(root)) = (turn["id"].as_str(), turn["rootTurnId"].as_str())
            && id != root
        {
            return false;
        }
        match (params["threadId"].as_str(), self.thread.as_deref()) {
            (Some(event), Some(parent)) => event == parent,
            _ => true,
        }
    }

    fn notification(&mut self, method: &str, params: &Value) -> Step {
        let mut step = Step::default();
        if (method.starts_with("item/") || method.starts_with("turn/")) && !self.of_parent(params) {
            return step;
        }
        let mut update = |u: Value| step.events.push(Event::Update(u));
        match method {
            "item/started" => {
                let item = &params["item"];
                if item["type"] == "commandExecution" {
                    update(items::command_started(item));
                }
            }
            "item/completed" => {
                let item = &params["item"];
                match item["type"].as_str() {
                    Some("commandExecution") => update(items::command_completed(item)),
                    // The whole message at once, as the legacy log shows it: a stream of
                    // deltas would be cut in two by anything logged in between (a note).
                    Some("agentMessage") => {
                        let text = item["text"].as_str().unwrap_or("");
                        if !text.is_empty() {
                            let content = json!({"type": "text", "text": text});
                            update(
                                json!({"sessionUpdate": "agent_message_chunk", "content": content}),
                            );
                        }
                    }
                    _ => {}
                }
            }
            "item/reasoning/summaryTextDelta" | "item/reasoning/textDelta" => {
                let content = json!({"type": "text", "text": params["delta"]});
                update(json!({"sessionUpdate": "agent_thought_chunk", "content": content}));
            }
            "thread/tokenUsage/updated" => {
                let parent = self.thread.as_deref();
                step.events.extend(self.usage.updated(params, parent));
            }
            "account/rateLimits/updated" => self.reset = items::reset_of(params).or(self.reset),
            "turn/started" => {
                if let Some(turn) = params["turn"]["id"].as_str() {
                    step.write = self.started(turn);
                }
            }
            "turn/completed" => {
                let turn = &params["turn"];
                if self.turn.as_deref().is_none_or(|t| turn["id"] == t) {
                    self.turn = None;
                    self.asks.clear();
                    step.events.extend(self.usage.turn_ended());
                    step.events
                        .push(Event::TurnEnd(items::turn_end(turn, self.reset)));
                }
            }
            _ => {}
        }
        step
    }
}

impl Translator for Codex {
    /// `thread/resume` answers only when Codex has found the thread.
    fn resume_confirms(&self) -> bool {
        true
    }

    fn start(&mut self, open: &Open) -> Step {
        self.mode = open.mode.clone();
        self.open = Some(open.clone());
        let params = json!({
            "clientInfo": {"name": concat!(env!("BRAND_ID"), "-acp-codex"), "title": crate::brand::COMMAND, "version": env!("CARGO_PKG_VERSION")},
            "capabilities": {},
        });
        Step {
            write: vec![self.request("initialize", params, Pending::Initialize)],
            ..Step::default()
        }
    }

    fn on_line(&mut self, line: &Value) -> Step {
        match (line["method"].as_str(), line.get("id")) {
            (Some(method), Some(id)) => self.server_request(id, method, &line["params"]),
            (Some(method), None) => self.notification(method, &line["params"]),
            (None, Some(id)) => match id.as_u64() {
                Some(id) => self.reply(id, line),
                None => Step::default(),
            },
            (None, None) => Step::default(),
        }
    }

    fn prompt(&mut self, text: &str) -> Vec<String> {
        let Some(thread) = self.thread.clone() else {
            return Vec::new();
        };
        // No `sandboxPolicy`: on `turn/start` it would replace the thread's own sandbox (the
        // network, the writable roots of a linked worktree) for this turn and the later ones.
        let mut params = json!({
            "threadId": thread,
            "input": [{"type": "text", "text": text}],
        });
        if self.mode_switched {
            params["sandboxPolicy"] = if self.mode == "plan" {
                json!({"type": "readOnly"})
            } else {
                json!({"type": "workspaceWrite"})
            };
        }
        self.usage.turn_started();
        vec![self.request("turn/start", params, Pending::Turn)]
    }

    fn cancel(&mut self) -> Vec<String> {
        // What waits for an answer would hold the turn: refuse it, and interrupt.
        let mut lines: Vec<String> = self
            .asks
            .drain()
            .map(|(_, id)| {
                json!({"jsonrpc": "2.0", "id": id, "result": {"decision": "cancel"}}).to_string()
            })
            .collect();
        lines.extend(self.interrupt());
        lines
    }

    fn steer(&mut self, text: &str) -> Option<(u64, Vec<String>)> {
        let (thread, turn) = (self.thread.clone()?, self.turn.clone()?);
        let params = json!({
            "threadId": thread,
            "expectedTurnId": turn,
            "input": [{"type": "text", "text": text}],
        });
        let id = self.next_id + 1;
        Some((
            id,
            vec![self.request("turn/steer", params, Pending::Steer(id))],
        ))
    }

    /// Codex's approval reply carries no message, so a denial's reason reaches the agent in the
    /// client's follow-up turn instead. `decline` lets the turn go on; only `cancel` ends it.
    fn answer(&mut self, ask: &str, allow: bool, _reason: Option<&str>) -> Vec<String> {
        let Some(id) = self.asks.remove(ask) else {
            return Vec::new();
        };
        let decision = if allow { "accept" } else { "decline" };
        let line = json!({"jsonrpc": "2.0", "id": id, "result": {"decision": decision}});
        vec![line.to_string()]
    }

    fn set_mode(&mut self, mode: &str) -> Result<Vec<String>, String> {
        if !known_mode(mode) {
            return Err(format!("unknown mode `{mode}`"));
        }
        self.mode_switched |= self.mode != mode;
        self.mode = mode.to_owned();
        Ok(Vec::new())
    }
}
