//! The ACP client of one session: `initialize`, `session/new` (or `session/resume`), then the
//! turns. It owns the connection, so everything the board needs to know about the run it
//! writes straight into `Observed`: the native session id, whether a turn runs, how many have
//! ended, the tools that were denied, and a usage limit.
//!
//! A message for a session that is mid-turn goes in through the adapter's `_session/steering`
//! extension. An adapter without it (or one that answers `promptRequired`) leaves the
//! message to the client: it is queued as the next turn, or, when steering is not offered at
//! all, refused so the note stays for the hook, as for any live session that cannot take it.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{
    CancelNotification, ContentBlock, InitializeRequest, LoadSessionRequest, NewSessionRequest,
    PromptRequest, PromptResponse, RequestPermissionRequest, ResumeSessionRequest,
    SessionNotification, SetSessionModeRequest, TextContent,
};
use agent_client_protocol::{Agent, Client, ErrorCode, UntypedMessage};
use futures_util::future::{BoxFuture, Fuse};
use futures_util::{FutureExt, select};
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::oneshot;

use super::answers::answer;
use super::channel::Command;
use crate::rap::SessionPhase;
use crate::rap::scheduler::live::{LiveError, LiveInput, now_millis};
use crate::rap::scheduler::output::Observed;
use crate::rap::scheduler::worker::now_secs;

/// How long a steering request waits for its reply.
const STEER_WAIT: Duration = Duration::from_secs(20);

/// Where a rate limit with no reset time of its own is retried.
const LIMIT_RETRY_SECS: i64 = 300;

/// What the client needs to know about the session it opens.
pub(super) struct Session {
    pub(super) workspace: PathBuf,
    /// The id of the session to resume, when the work item has one.
    pub(super) native_id: Option<String>,
    pub(super) phase: SessionPhase,
    /// The adapter's permission mode to select after the session is open, when it has one.
    pub(super) mode: Option<&'static str>,
    /// The first message.
    pub(super) prompt: String,
}

fn text_prompt(text: &str) -> Vec<ContentBlock> {
    vec![ContentBlock::Text(TextContent::new(text))]
}

fn is_usage_limit(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("usage limit") || lower.contains("rate limit") || lower.contains("limit reached")
}

/// The name of the outcome in a steering reply: `{"outcome": "injected"}` or
/// `{"outcome": {"type": "injected"}}`.
fn outcome_of(reply: &Value) -> Option<&str> {
    let outcome = reply.get("outcome")?;
    outcome
        .as_str()
        .or_else(|| outcome.get("type").and_then(Value::as_str))
}

/// The channels the client listens on besides the connection.
pub(super) struct Wiring {
    pub(super) commands: UnboundedReceiver<Command>,
    /// Resolves when the child's output has ended.
    pub(super) ended: oneshot::Receiver<()>,
    /// How many lines have been written to the child.
    pub(super) written: Arc<AtomicUsize>,
}

/// Run the session until the connection ends.
pub(super) async fn run(
    transport: impl agent_client_protocol::ConnectTo<Client>,
    session: Session,
    wiring: Wiring,
    observed: Observed,
    input: Arc<LiveInput>,
) -> agent_client_protocol::Result<()> {
    let phase = session.phase;
    let Wiring {
        mut commands,
        mut ended,
        written,
    } = wiring;
    let denied = observed.clone();
    Client
        .v1()
        .name("rap")
        .on_receive_notification(
            async move |_update: SessionNotification, _cx| Ok(()),
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |request: RequestPermissionRequest, responder, _cx| {
                responder.respond(answer(phase, &denied, &request))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(transport, async move |cx: ConnectionTo<Agent>| {
            drive(
                &cx,
                session,
                &mut commands,
                &mut ended,
                &written,
                &observed,
                &input,
            )
            .await
        })
        .await
}

async fn drive(
    cx: &ConnectionTo<Agent>,
    session: Session,
    commands: &mut UnboundedReceiver<Command>,
    ended: &mut oneshot::Receiver<()>,
    written: &AtomicUsize,
    observed: &Observed,
    input: &LiveInput,
) -> agent_client_protocol::Result<()> {
    let init = cx
        .send_request(InitializeRequest::new(ProtocolVersion::V1))
        .block_task()
        .await?;
    let steering = init
        .meta
        .as_ref()
        .and_then(|m| m.get("steering"))
        .and_then(|s| s.get("supported"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let caps = &init.agent_capabilities;
    let id = match &session.native_id {
        Some(id) if caps.session_capabilities.resume.is_some() => {
            cx.send_request(ResumeSessionRequest::new(id.clone(), &session.workspace))
                .block_task()
                .await?;
            id.clone()
        }
        Some(id) if caps.load_session => {
            cx.send_request(LoadSessionRequest::new(id.clone(), &session.workspace))
                .block_task()
                .await?;
            id.clone()
        }
        // The adapter cannot reopen the session: a fresh one carries on from the message.
        _ => cx
            .send_request(NewSessionRequest::new(&session.workspace))
            .block_task()
            .await?
            .session_id
            .to_string(),
    };
    observed.set_native_id(Some(id.clone()));
    let session_id = agent_client_protocol::v1::schema::SessionId::new(id.clone());
    if let Some(mode) = session.mode {
        // A mode the adapter does not know leaves it in its own default.
        let _ = cx
            .send_request(SetSessionModeRequest::new(session_id.clone(), mode))
            .block_task()
            .await;
    }

    let mut queue: VecDeque<String> = VecDeque::from([session.prompt]);
    let mut turn: Fuse<BoxFuture<'static, agent_client_protocol::Result<PromptResponse>>> =
        idle_turn();
    let mut running = false;
    loop {
        if !running && let Some(text) = queue.pop_front() {
            observed.turn_active.store(true, Ordering::SeqCst);
            observed
                .last_turn_event_ms
                .store(now_millis(), Ordering::SeqCst);
            turn = cx
                .send_request(PromptRequest::new(session_id.clone(), text_prompt(&text)))
                .block_task()
                .boxed()
                .fuse();
            running = true;
        }
        let event = select! {
            response = turn => Event::Turn(response),
            command = commands.recv().fuse() => Event::Command(command),
            _ = (&mut *ended).fuse() => Event::Gone,
        };
        match event {
            Event::Turn(response) => {
                turn = idle_turn();
                running = false;
                observed.turn_active.store(false, Ordering::SeqCst);
                observed
                    .last_turn_event_ms
                    .store(now_millis(), Ordering::SeqCst);
                match response {
                    Ok(_) => {
                        observed.turns_ended.fetch_add(1, Ordering::SeqCst);
                    }
                    Err(error) => {
                        if is_usage_limit(&error.message) {
                            *observed
                                .rate_limit_until
                                .lock()
                                .unwrap_or_else(|e| e.into_inner()) =
                                Some(now_secs() + LIMIT_RETRY_SECS);
                        }
                        // The turn failed: end the session, which the board counts as a
                        // failed run, not a finished one.
                        input.close();
                        return Ok(());
                    }
                }
            }
            Event::Command(None) | Event::Gone => return Ok(()),
            Event::Command(Some(Command::Cancel { reply })) => {
                let before = written.load(Ordering::SeqCst);
                let sent = cx.send_notification(CancelNotification::new(session_id.clone()));
                // The caller closes the input next, so the line has to be out first.
                for _ in 0..200 {
                    if written.load(Ordering::SeqCst) > before {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                let _ = reply.send(sent.map_err(|_| LiveError::Closed));
            }
            Event::Command(Some(Command::Note { text, reply })) => {
                let result = if !running {
                    queue.push_back(text);
                    Ok(())
                } else if steering {
                    steer(cx, &id, &text, &mut queue).await
                } else {
                    Err(LiveError::NotReady)
                };
                let _ = reply.send(result);
            }
        }
    }
}

enum Event {
    Turn(agent_client_protocol::Result<PromptResponse>),
    Command(Option<Command>),
    /// The child's output ended: the session is over.
    Gone,
}

/// The stand-in for the turn while none runs: it never finishes.
fn idle_turn() -> Fuse<BoxFuture<'static, agent_client_protocol::Result<PromptResponse>>> {
    futures_util::future::pending().boxed().fuse()
}

/// Steer `text` into the running turn. A turn that cannot take it leaves it queued for the
/// next one.
async fn steer(
    cx: &ConnectionTo<Agent>,
    session: &str,
    text: &str,
    queue: &mut VecDeque<String>,
) -> Result<(), LiveError> {
    let params = json!({
        "sessionId": session,
        "prompt": [{"type": "text", "text": text}],
        "_meta": {"steering": {"idleBehavior": "promptRequired"}},
    });
    let request =
        UntypedMessage::new("_session/steering", params).map_err(|_| LiveError::Closed)?;
    let reply = tokio::time::timeout(STEER_WAIT, cx.send_request(request).block_task()).await;
    match reply {
        Ok(Ok(reply)) => match outcome_of(&reply) {
            Some("promptRequired") => {
                queue.push_back(text.to_owned());
                Ok(())
            }
            Some("failed") => Err(LiveError::Closed),
            _ => Ok(()),
        },
        Ok(Err(error)) if error.code == ErrorCode::METHOD_NOT_FOUND => Err(LiveError::NotReady),
        _ => Err(LiveError::Closed),
    }
}
