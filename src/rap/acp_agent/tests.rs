//! The agents over the crate's in-memory channel: the board's side is an ACP client built on
//! the same crate, the CLI is a fake script (`tests/fixtures/fake_*`) that prints what the
//! recorded sessions show. Each test runs in its own process (nextest), so the environment
//! variables that point at the fake are its own.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{
    ContentBlock, InitializeRequest, NewSessionRequest, PromptRequest, RequestPermissionOutcome,
    RequestPermissionRequest, RequestPermissionResponse, ResumeSessionRequest,
    SelectedPermissionOutcome, SessionNotification, SetSessionModeRequest, TextContent,
};
use agent_client_protocol::{Agent, Channel, Client, UntypedMessage};
use serde_json::{Value, json};

use super::server::{Adapter, serve};

pub(super) fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// What the client side saw.
#[derive(Clone, Default)]
pub(super) struct Seen {
    pub updates: Arc<Mutex<Vec<Value>>>,
    pub asks: Arc<Mutex<Vec<Value>>>,
}

impl Seen {
    /// The text of the agent's message chunks so far.
    pub fn text(&self) -> String {
        let updates = self.updates.lock().unwrap();
        updates
            .iter()
            .filter(|u| u["sessionUpdate"] == "agent_message_chunk")
            .filter_map(|u| u["content"]["text"].as_str())
            .collect()
    }

    pub fn has_update(&self, kind: &str) -> bool {
        let updates = self.updates.lock().unwrap();
        updates.iter().any(|u| u["sessionUpdate"] == kind)
    }

    /// Wait until the agent's text holds `needle`.
    pub async fn wait_for_text(&self, needle: &str) {
        for _ in 0..500 {
            if self.text().contains(needle) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("no `{needle}` in {:?}", self.text());
    }
}

pub(super) fn prompt(session: &str, text: &str) -> PromptRequest {
    PromptRequest::new(
        session.to_owned(),
        vec![ContentBlock::Text(TextContent::new(text))],
    )
}

/// Run the agent of `adapter` against a client whose permission policy is `allow` (given the
/// `toolCall` of each request), and `body` as the client's session.
pub(super) async fn with_agent<F>(adapter: &'static Adapter, allow: fn(&Value) -> bool, body: F)
where
    F: AsyncFnOnce(ConnectionTo<Agent>, Seen) -> agent_client_protocol::Result<()>,
{
    let (agent_end, client_end) = Channel::duplex();
    let seen = Seen::default();
    let (updates, asks) = (seen.updates.clone(), seen.asks.clone());
    let agent = serve(adapter, agent_end);
    let client = Client
        .v1()
        .name("test-client")
        .on_receive_notification(
            async move |note: SessionNotification, _cx| {
                let value = serde_json::to_value(&note.update).unwrap();
                updates.lock().unwrap().push(value);
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |request: RequestPermissionRequest, responder, _cx| {
                let call = serde_json::to_value(&request.tool_call).unwrap();
                asks.lock().unwrap().push(call.clone());
                let wanted = if allow(&call) { "allow" } else { "reject" };
                let outcome = request
                    .options
                    .iter()
                    .find(|o| &*o.option_id.0 == wanted)
                    .map(|o| {
                        RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(
                            o.option_id.clone(),
                        ))
                    })
                    .unwrap_or(RequestPermissionOutcome::Cancelled);
                responder.respond(RequestPermissionResponse::new(outcome))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(client_end, async move |cx: ConnectionTo<Agent>| {
            body(cx, seen).await
        });
    let (served, ran) = tokio::join!(agent, client);
    served.unwrap();
    ran.unwrap();
}

pub(super) async fn initialize(cx: &ConnectionTo<Agent>) -> Value {
    let response = cx
        .send_request(InitializeRequest::new(ProtocolVersion::V1))
        .block_task()
        .await
        .unwrap();
    serde_json::to_value(response).unwrap()
}

pub(super) async fn new_session(cx: &ConnectionTo<Agent>, cwd: &Path) -> String {
    let response = cx
        .send_request(NewSessionRequest::new(cwd))
        .block_task()
        .await
        .unwrap();
    response.session_id.to_string()
}

pub(super) fn stop_reason(response: &impl serde::Serialize) -> String {
    serde_json::to_value(response).unwrap()["stopReason"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn the_agent_offers_resume_load_and_steering() {
    with_agent(
        &super::codex::ADAPTER,
        |_| true,
        async |cx, _| {
            let init = initialize(&cx).await;
            assert_eq!(init["agentCapabilities"]["loadSession"], true);
            assert!(init["agentCapabilities"]["sessionCapabilities"]["resume"].is_object());
            assert_eq!(init["_meta"]["steering"]["supported"], true);
            Ok(())
        },
    )
    .await;
}

#[tokio::test]
async fn a_session_that_is_not_open_answers_with_an_error() {
    with_agent(
        &super::codex::ADAPTER,
        |_| true,
        async |cx, _| {
            initialize(&cx).await;
            assert!(
                cx.send_request(prompt("none", "x"))
                    .block_task()
                    .await
                    .is_err()
            );
            let extension = UntypedMessage::new("_session/steering", json!({"prompt": []}))?;
            assert!(cx.send_request(extension).block_task().await.is_err());
            let unknown = UntypedMessage::new("session/nope", json!({}))?;
            let error = cx.send_request(unknown).block_task().await.unwrap_err();
            assert_eq!(
                error.code,
                agent_client_protocol::ErrorCode::METHOD_NOT_FOUND
            );
            Ok(())
        },
    )
    .await;
}

#[tokio::test]
async fn set_mode_and_resume_reach_the_cli() {
    let log = tempfile::NamedTempFile::new().unwrap();
    // SAFETY: nextest runs each test in its own process.
    unsafe {
        std::env::set_var(
            crate::env_name!("CODEX_PATH"),
            fixture("fake_codex_app_server.py"),
        );
        std::env::set_var("FAKE_CODEX_LOG", log.path());
    }
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_owned();
    with_agent(
        &super::codex::ADAPTER,
        |_| true,
        async move |cx, seen| {
            initialize(&cx).await;
            let resume = ResumeSessionRequest::new("T9".to_owned(), &cwd);
            cx.send_request(resume).block_task().await?;
            let mode = SetSessionModeRequest::new("T9".to_owned(), "plan");
            cx.send_request(mode).block_task().await?;
            let bad = SetSessionModeRequest::new("T9".to_owned(), "yolo");
            assert!(cx.send_request(bad).block_task().await.is_err());
            let done = cx.send_request(prompt("T9", "hi")).block_task().await?;
            assert_eq!(stop_reason(&done), "end_turn");
            assert_eq!(seen.text(), "echo: hi");
            Ok(())
        },
    )
    .await;
    let sent = std::fs::read_to_string(log.path()).unwrap();
    let lines: Vec<Value> = sent
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let resume = lines
        .iter()
        .find(|l| l["method"] == "thread/resume")
        .unwrap();
    assert_eq!(resume["params"]["threadId"], "T9");
    let turn = lines.iter().find(|l| l["method"] == "turn/start").unwrap();
    // The client switched the mode, so this turn says which sandbox it runs in.
    assert_eq!(turn["params"]["sandboxPolicy"], json!({"type": "readOnly"}));
}

#[tokio::test]
async fn an_agent_whose_cli_is_missing_says_so() {
    // SAFETY: as above.
    unsafe { std::env::set_var(crate::env_name!("CODEX_PATH"), "/nonexistent/codex") };
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_owned();
    with_agent(
        &super::codex::ADAPTER,
        |_| true,
        async move |cx, _| {
            initialize(&cx).await;
            let error = cx
                .send_request(NewSessionRequest::new(&cwd))
                .block_task()
                .await
                .unwrap_err();
            // The message names the CLI, so the run log says which one is missing.
            assert!(
                error.message.contains("/nonexistent/codex"),
                "{}",
                error.message
            );
            assert!(error.message.contains("was not found"), "{}", error.message);
            Ok(())
        },
    )
    .await;
}

#[test]
fn the_command_line_is_read_before_anything_starts() {
    assert_eq!(
        super::run_from_args(&["agboard".into(), "acp".into()]),
        Some(2)
    );
    assert_eq!(super::run_from_args(&["agboard".into(), "ls".into()]), None);
}
