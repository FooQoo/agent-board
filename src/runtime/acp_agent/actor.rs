//! The task that owns one session: the child process, its translator, and the replies still
//! owed to the client. It reads what the child prints and what the client asks, one at a
//! time, so a permission answer, a cancel, and a line of output never race.

use std::collections::HashMap;
use std::sync::Arc;

use agent_client_protocol::v1::schema::{RequestPermissionOutcome, RequestPermissionRequest};
use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{Client, Error, UntypedMessage};
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use super::bridge::{Bridge, Lines};
use super::translate::{Ask, Event, Open, Translator, TurnEnd, asks_to_sign_in, modes};

pub type Reply = Responder;

/// What the connection's handlers ask of the session.
pub enum Cmd {
    Prompt {
        text: String,
        reply: Reply,
    },
    Cancel,
    SetMode {
        mode: String,
        reply: Reply,
    },
    Steer {
        text: String,
        reply: Reply,
    },
    /// The client's decision on a permission request, and, for a denial, the reason it gave in
    /// `_meta.board.denied`.
    Decision {
        ask: String,
        allow: bool,
        reason: Option<String>,
    },
}

pub struct Actor {
    pub translator: Box<dyn Translator>,
    pub bridge: Arc<Bridge>,
    pub cx: ConnectionTo<Client>,
    /// Where decisions come back to this task.
    pub me: UnboundedSender<Cmd>,
    pub open: Open,
    /// Whether the open request was `session/new` (its reply carries the id).
    pub is_new: bool,
    pub open_reply: Option<Reply>,
}

/// An error for the client. A message that asks the user to sign in is "authentication
/// required", so the client stops without retrying.
fn error(message: impl Into<String>) -> Error {
    let message = message.into();
    let mut error = if asks_to_sign_in(&message) {
        Error::auth_required()
    } else {
        Error::internal_error()
    };
    error.message = message;
    error
}

struct State {
    session: String,
    prompt: Option<Reply>,
    steers: HashMap<u64, Reply>,
}

impl Actor {
    /// Run until the client closes the session or the child's output ends.
    pub async fn run(mut self, mut lines: Lines, mut cmds: UnboundedReceiver<Cmd>) {
        let first = self.translator.start(&self.open);
        let mut state = State {
            session: String::new(),
            prompt: None,
            steers: HashMap::new(),
        };
        if self.bridge.write(&first.write).is_err() {
            self.fail_open("the agent process closed its input");
            return;
        }
        if !self.events(&mut state, first.events) {
            self.bridge.kill();
            return;
        }
        loop {
            tokio::select! {
                line = lines.recv() => match line {
                    Some(Some(text)) => {
                        if !self.on_line(&mut state, &text) {
                            break;
                        }
                    }
                    _ => {
                        self.gone(&mut state);
                        break;
                    }
                },
                cmd = cmds.recv() => match cmd {
                    None => break,
                    Some(cmd) => self.on_cmd(&mut state, cmd),
                },
            }
        }
        self.bridge.kill();
    }

    fn write(&self, lines: Vec<String>) {
        if !lines.is_empty() {
            let _ = self.bridge.write(&lines);
        }
    }

    fn fail_open(&mut self, message: &str) {
        if let Some(reply) = self.open_reply.take() {
            let _ = reply.respond_with_error(error(message));
        }
    }

    /// The child ended: whatever is still owed gets an error.
    fn gone(&mut self, state: &mut State) {
        self.fail_open("the agent process ended before the session opened");
        if let Some(reply) = state.prompt.take() {
            let _ = reply.respond_with_error(error("the agent process ended during the turn"));
        }
        for (_, reply) in state.steers.drain() {
            let _ = reply.respond(json!({"outcome": "failed"}));
        }
    }

    /// Handle one line of the child's output. `false` ends the session.
    fn on_line(&mut self, state: &mut State, text: &str) -> bool {
        let Ok(value) = serde_json::from_str::<Value>(text) else {
            return true;
        };
        let step = self.translator.on_line(&value);
        self.write(step.write);
        self.events(state, step.events)
    }

    /// Act on the events of a step. `false` ends the session.
    fn events(&mut self, state: &mut State, events: Vec<Event>) -> bool {
        for event in events {
            match event {
                Event::Opened(id) => {
                    state.session = id.clone();
                    if let Some(reply) = self.open_reply.take() {
                        let mut body = json!({ "modes": modes(&self.open.mode) });
                        if self.is_new || self.translator.resume_confirms() {
                            body["sessionId"] = json!(id);
                        }
                        let _ = reply.respond(body);
                    }
                }
                Event::OpenFailed(message) => {
                    self.fail_open(&message);
                    return false;
                }
                Event::Update(update) => {
                    let params = json!({"sessionId": state.session, "update": update});
                    if let Ok(message) = UntypedMessage::new("session/update", params) {
                        let _ = self.cx.send_notification(message);
                    }
                }
                Event::Ask(ask) => self.ask(&state.session, ask),
                Event::SteerDone { id, ok } => {
                    if let Some(reply) = state.steers.remove(&id) {
                        let outcome = if ok { "injected" } else { "failed" };
                        let _ = reply.respond(json!({ "outcome": outcome }));
                    }
                }
                Event::TurnEnd(end) => {
                    if let Some(reply) = state.prompt.take() {
                        let _ = match end {
                            TurnEnd::Stopped(reason) => {
                                reply.respond(json!({ "stopReason": reason }))
                            }
                            TurnEnd::Failed(failure) => {
                                let mut e = error(failure.message);
                                if failure.auth_required {
                                    let message = std::mem::take(&mut e.message);
                                    e = Error::auth_required();
                                    e.message = message;
                                }
                                if failure.rate_limit {
                                    let mut data = json!({"errorKind": "rate_limit"});
                                    if let Some(at) = failure.resets_at {
                                        data["rateLimit"] = json!({ "resetsAt": at });
                                    }
                                    e = e.data(data);
                                }
                                reply.respond_with_error(e)
                            }
                        };
                    }
                }
            }
        }
        true
    }

    /// Forward a permission request to the client and bring its answer back as a command.
    fn ask(&self, session: &str, ask: Ask) {
        let request = serde_json::from_value::<RequestPermissionRequest>(json!({
            "sessionId": session,
            "toolCall": ask.tool_call,
            "options": [
                {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
                {"optionId": "reject", "name": "Reject", "kind": "reject_once"},
            ],
        }));
        let me = self.me.clone();
        let cx = self.cx.clone();
        let Ok(request) = request else {
            let _ = me.send(Cmd::Decision {
                ask: ask.id,
                allow: false,
                reason: None,
            });
            return;
        };
        let id = ask.id;
        let _ = self.cx.spawn(async move {
            let answer = cx.send_request(request).block_task().await.ok();
            let reason = answer.as_ref().and_then(|r| denied_reason(r.meta.as_ref()));
            let allow = matches!(
                answer.map(|r| r.outcome),
                Some(RequestPermissionOutcome::Selected(s)) if &*s.option_id.0 == "allow"
            );
            let _ = me.send(Cmd::Decision {
                ask: id,
                allow,
                reason,
            });
            Ok(())
        });
    }

    fn on_cmd(&mut self, state: &mut State, cmd: Cmd) {
        match cmd {
            Cmd::Prompt { text, reply } => {
                if state.prompt.is_some() {
                    let mut e = Error::invalid_request();
                    e.message = "a turn is already running".into();
                    let _ = reply.respond_with_error(e);
                    return;
                }
                let lines = self.translator.prompt(&text);
                self.write(lines);
                state.prompt = Some(reply);
            }
            Cmd::Cancel => {
                let lines = self.translator.cancel();
                self.write(lines);
            }
            Cmd::SetMode { mode, reply } => match self.translator.set_mode(&mode) {
                Ok(lines) => {
                    self.write(lines);
                    let _ = reply.respond(json!({}));
                }
                Err(message) => {
                    let mut e = Error::invalid_params();
                    e.message = message;
                    let _ = reply.respond_with_error(e);
                }
            },
            Cmd::Steer { text, reply } => match self.translator.steer(&text) {
                None => {
                    let _ = reply.respond(json!({"outcome": "promptRequired"}));
                }
                Some((0, lines)) => {
                    self.write(lines);
                    let _ = reply.respond(json!({"outcome": "injected"}));
                }
                Some((id, lines)) => {
                    self.write(lines);
                    state.steers.insert(id, reply);
                }
            },
            Cmd::Decision { ask, allow, reason } => {
                let lines = self.translator.answer(&ask, allow, reason.as_deref());
                self.write(lines);
            }
        }
    }
}

/// The reason the board's client gives for a denial, in the reply's `_meta.board.denied`.
fn denied_reason(meta: Option<&serde_json::Map<String, Value>>) -> Option<String> {
    meta?
        .get("board")?
        .get("denied")?
        .as_str()
        .filter(|text| !text.trim().is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use agent_client_protocol::ErrorCode;

    use super::*;

    #[test]
    fn the_reason_of_a_denial_is_read_from_the_reply() {
        let meta = |value: Value| value.as_object().cloned();
        let denied = meta(json!({"board": {"denied": "This was not allowed: `make`."}}));
        assert_eq!(
            denied_reason(denied.as_ref()).as_deref(),
            Some("This was not allowed: `make`.")
        );
        assert_eq!(denied_reason(None), None);
        assert_eq!(denied_reason(meta(json!({"board": {}})).as_ref()), None);
        assert_eq!(
            denied_reason(meta(json!({"board": {"denied": " "}})).as_ref()),
            None
        );
    }

    #[test]
    fn a_message_that_asks_for_a_sign_in_is_authentication_required() {
        let signed_out = error("Invalid API key · Please run /login");
        assert_eq!(signed_out.code, ErrorCode::AUTH_REQUIRED);
        assert_eq!(signed_out.message, "Invalid API key · Please run /login");
        assert_eq!(error("the build failed").code, ErrorCode::INTERNAL_ERROR);
    }
}
