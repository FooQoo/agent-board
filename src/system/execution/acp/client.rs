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
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{
    CancelNotification, ContentBlock, InitializeRequest, LoadSessionRequest, NewSessionRequest,
    PromptRequest, PromptResponse, RequestPermissionRequest, ResumeSessionRequest,
    SessionNotification, SetSessionModeRequest, StopReason, TextContent,
};
use agent_client_protocol::{Agent, Client};
use futures_util::future::{BoxFuture, Fuse};
use futures_util::{FutureExt, select};
use serde_json::Value;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::oneshot;

use super::answers::answer;
use super::channel::Command;
use super::failure;
use super::limit::{limit_text, usage_limit_until};
use super::open::{Way, way};
use super::said::keep_text;
use super::steer::steer;
use super::told::Told;
use super::transport::notice;
use super::usage;
use crate::system::execution::live::{LiveError, LiveInput, now_millis};
use crate::system::execution::output::Observed;
use crate::system::scheduler::now_secs;

pub(super) use super::session::Session;

fn text_prompt(text: &str) -> Vec<ContentBlock> {
    vec![ContentBlock::Text(TextContent::new(text))]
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
    let permissions = session.permissions.clone();
    let Wiring {
        mut commands,
        mut ended,
        written,
    } = wiring;
    let denied = observed.clone();
    let said = observed.clone();
    let heard = observed.clone();
    let log = session.log.clone();
    let lang = session.lang;
    Client
        .v1()
        .name(crate::brand::ID)
        .on_receive_notification(
            async move |update: SessionNotification, _cx| {
                keep_text(&said, &update);
                usage::hear_update(&heard, &update);
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |request: RequestPermissionRequest, responder, _cx| {
                responder.respond(answer(
                    &permissions,
                    &denied,
                    &request,
                    Some((log.as_path(), lang)),
                ))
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
    mut session: Session,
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
    let how = way(
        session.native_id.is_some(),
        session.resume,
        caps.session_capabilities.resume.is_some(),
        caps.load_session,
    );
    let id = match (how, &session.native_id) {
        (Way::Resume, Some(id)) => {
            cx.send_request(ResumeSessionRequest::new(id.clone(), &session.workspace))
                .block_task()
                .await?;
            id.clone()
        }
        (Way::Load, Some(id)) => {
            cx.send_request(LoadSessionRequest::new(id.clone(), &session.workspace))
                .block_task()
                .await?;
            id.clone()
        }
        // The adapter cannot reopen the session: a fresh one carries on from the message.
        _ => {
            // The earlier runs' work goes with the first message of the session that replaces it.
            if session.native_id.is_some()
                && let Some(text) = session.new_session_prompt.take()
            {
                session.prompt = text;
            }
            cx.send_request(NewSessionRequest::new(&session.workspace))
                .block_task()
                .await?
                .session_id
                .to_string()
        }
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
    let mut told = Told::new(session.permissions.clone());
    // Set once the board has sent `session/cancel`: a turn that fails after it was cut off.
    let mut cancel_sent = false;
    loop {
        if !running && let Some(text) = queue.pop_front() {
            told.turn_starts(observed);
            observed.turn_active.store(true, Ordering::SeqCst);
            observed
                .last_turn_event_ms
                .store(now_millis(), Ordering::SeqCst);
            let text = session
                .board
                .as_ref()
                .map_or(text.clone(), |board| board.wrap(&text));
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
                    Ok(response) => {
                        usage::turn_answered(observed, &response);
                        let cancelled = response.stop_reason == StopReason::Cancelled;
                        told.after_turn(
                            observed,
                            cancelled,
                            (&session.log, session.lang),
                            &mut queue,
                        );
                        observed.turns_ended.fetch_add(1, Ordering::SeqCst);
                    }
                    Err(error) => {
                        usage::turn_failed(observed, &error);
                        if let Some(until) = usage_limit_until(&error, now_secs()) {
                            *observed
                                .rate_limit_until
                                .lock()
                                .unwrap_or_else(|e| e.into_inner()) = Some(until);
                            notice(
                                &session.log,
                                "warning",
                                &limit_text(&error, until, session.lang),
                            );
                        } else {
                            failure::record_turn_error(
                                &error,
                                cancel_sent,
                                observed,
                                &session.log,
                                session.lang,
                            );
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
                cancel_sent = true;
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
                } else if session.queue_notes {
                    queue.push_back(text);
                    Ok(())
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
