//! The ACP connection of `agboard acp <provider>`: the agent side of the protocol, built on the
//! `agent-client-protocol` crate. It answers `initialize`, opens the one session the process
//! serves (`session/new`, `session/resume`, `session/load`), and hands every other request to
//! the session's task (`actor`). The client owns the policy: this side only forwards.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{
    CancelNotification, ContentBlock, InitializeRequest, LoadSessionRequest, NewSessionRequest,
    PromptRequest, ResumeSessionRequest, SetSessionModeRequest,
};
use agent_client_protocol::{Agent, Client, ConnectTo, Error, UntypedMessage};
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use super::actor::{Actor, Cmd, Reply};
use super::bridge::{Bridge, Launch};
use super::translate::{Open, Translator};

/// The CLI to start and the translator that reads it.
pub type Prepared = (Launch, Box<dyn Translator>);

/// One provider: how its CLI is started and which translator reads it.
pub struct Adapter {
    pub name: &'static str,
    pub prepare: fn(&Open) -> Result<Prepared, String>,
}

#[derive(Default)]
struct Shared {
    commands: Mutex<Option<UnboundedSender<Cmd>>>,
    bridge: Mutex<Option<Arc<Bridge>>>,
}

impl Shared {
    /// Hand `command` to the session; when there is none (or it ended), answer the request
    /// that came with it.
    fn send(&self, command: Cmd) -> Result<(), Error> {
        let guard = self.commands.lock().unwrap_or_else(|e| e.into_inner());
        let refused = match guard.as_ref() {
            Some(tx) => tx.send(command).err().map(|e| e.0),
            None => Some(command),
        };
        match refused {
            Some(
                Cmd::Prompt { reply, .. } | Cmd::SetMode { reply, .. } | Cmd::Steer { reply, .. },
            ) => no_session(reply),
            _ => Ok(()),
        }
    }
}

/// The mode a session starts in: `INITIAL_AGENT_MODE` of the client's launch (`read-only` is
/// a planning session), else execution.
fn initial_mode() -> &'static str {
    match std::env::var("INITIAL_AGENT_MODE").as_deref() {
        Ok("read-only" | "plan") => "plan",
        _ => "acceptEdits",
    }
}

fn failure(mut error: Error, message: impl Into<String>) -> Error {
    error.message = message.into();
    error
}

fn open(
    adapter: &'static Adapter,
    shared: &Shared,
    cx: &ConnectionTo<Client>,
    (cwd, resume, is_new): (PathBuf, Option<String>, bool),
    reply: Reply,
) -> Result<(), Error> {
    if shared
        .commands
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some()
    {
        return reply.respond_with_error(failure(
            Error::invalid_request(),
            "this agent serves one session per process",
        ));
    }
    let open = Open {
        cwd,
        resume,
        mode: initial_mode().to_owned(),
    };
    let started = (adapter.prepare)(&open)
        .and_then(|(launch, translator)| Bridge::spawn(&launch).map(|b| (b, translator)));
    let ((bridge, lines), translator) = match started {
        Ok(((bridge, lines), translator)) => ((bridge, lines), translator),
        Err(message) => return reply.respond_with_error(failure(Error::internal_error(), message)),
    };
    let bridge = Arc::new(bridge);
    let (me, commands) = unbounded_channel();
    *shared.commands.lock().unwrap_or_else(|e| e.into_inner()) = Some(me.clone());
    *shared.bridge.lock().unwrap_or_else(|e| e.into_inner()) = Some(bridge.clone());
    let actor = Actor {
        translator,
        bridge,
        cx: cx.clone(),
        me,
        open,
        is_new,
        open_reply: Some(reply),
    };
    cx.spawn(async move {
        actor.run(lines, commands).await;
        Ok(())
    })
}

fn text_of(prompt: &[ContentBlock]) -> String {
    prompt
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text(text) => Some(text.text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn no_session(reply: Reply) -> Result<(), Error> {
    reply.respond_with_error(failure(Error::invalid_request(), "no session is open"))
}

/// Serve the protocol on `transport` until the client closes it.
pub async fn serve(
    adapter: &'static Adapter,
    transport: impl ConnectTo<Agent>,
) -> Result<(), Error> {
    let shared = Arc::new(Shared::default());
    let (s_new, s_resume, s_load, s_prompt, s_cancel, s_mode, s_ext) = (
        shared.clone(),
        shared.clone(),
        shared.clone(),
        shared.clone(),
        shared.clone(),
        shared.clone(),
        shared.clone(),
    );
    let result = Agent
        .v1()
        .name(adapter.name)
        .on_receive_request(
            async move |_: InitializeRequest, responder, _cx| {
                let version = env!("CARGO_PKG_VERSION");
                let body = json!({
                    "protocolVersion": 1,
                    "agentCapabilities": {
                        "loadSession": true,
                        "sessionCapabilities": {"resume": {}},
                        "promptCapabilities": {},
                    },
                    "agentInfo": {"name": adapter.name, "version": version},
                    // The extension the board's client steers a running turn through.
                    "_meta": {"steering": {"supported": true}},
                });
                match serde_json::from_value(body) {
                    Ok(response) => responder.respond(response),
                    Err(e) => responder.respond_with_internal_error(e),
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: NewSessionRequest, responder, cx| {
                let reply = responder.erase_to_json();
                open(adapter, &s_new, &cx, (request.cwd, None, true), reply)
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: ResumeSessionRequest, responder, cx| {
                let reply = responder.erase_to_json();
                let id = request.session_id.to_string();
                open(
                    adapter,
                    &s_resume,
                    &cx,
                    (request.cwd, Some(id), false),
                    reply,
                )
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: LoadSessionRequest, responder, cx| {
                let reply = responder.erase_to_json();
                let id = request.session_id.to_string();
                open(adapter, &s_load, &cx, (request.cwd, Some(id), false), reply)
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: PromptRequest, responder, _cx| {
                let reply = responder.erase_to_json();
                let text = text_of(&request.prompt);
                s_prompt.send(Cmd::Prompt { text, reply })
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: SetSessionModeRequest, responder, _cx| {
                let reply = responder.erase_to_json();
                let mode = request.mode_id.to_string();
                s_mode.send(Cmd::SetMode { mode, reply })
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_notification(
            async move |_: CancelNotification, _cx| s_cancel.send(Cmd::Cancel),
            agent_client_protocol::on_receive_notification!(),
        )
        // Last: the extension requests, and a refusal for every other method.
        .on_receive_request(
            async move |message: UntypedMessage, responder, _cx| {
                let reply: Reply = responder;
                if message.method != "_session/steering" {
                    return reply.respond_with_error(Error::method_not_found());
                }
                let text = steering_text(&message.params);
                s_ext.send(Cmd::Steer { text, reply })
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_to(transport)
        .await;
    // The client is gone: so is the child.
    let bridge = shared
        .bridge
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(bridge) = bridge {
        bridge.kill();
    }
    result
}

/// The text of a steering request's `prompt`.
fn steering_text(params: &Value) -> String {
    params["prompt"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|block| block["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}
