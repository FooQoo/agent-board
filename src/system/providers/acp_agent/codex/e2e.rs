//! `agboard acp codex` end to end over the in-memory channel, against the fake app-server.

use agent_client_protocol::UntypedMessage;
use agent_client_protocol::v1::schema::CancelNotification;
use serde_json::{Value, json};

use super::ADAPTER;
use crate::system::providers::acp_agent::tests::{
    fixture, initialize, new_session, prompt, stop_reason, with_agent,
};

fn use_fake_codex() {
    // SAFETY: nextest runs each test in its own process.
    unsafe {
        std::env::set_var(
            crate::env_name!("CODEX_PATH"),
            fixture("fake_codex_app_server.py"),
        )
    };
}

/// The client's policy of these tests: commands that start with `cargo` are allowed.
fn cargo_only(call: &Value) -> bool {
    call["rawInput"]["command"][2]
        .as_str()
        .is_some_and(|c| c.starts_with("cargo"))
}

#[tokio::test]
async fn an_approval_goes_to_the_client_and_its_decision_back_to_codex() {
    use_fake_codex();
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_owned();
    with_agent(&ADAPTER, cargo_only, async move |cx, seen| {
        initialize(&cx).await;
        let session = new_session(&cx, &cwd).await;
        assert_eq!(session, "T1");
        let done = cx
            .send_request(prompt(&session, "run:cargo test"))
            .block_task()
            .await?;
        assert_eq!(stop_reason(&done), "end_turn");
        assert!(seen.text().contains("decision: accept"), "{}", seen.text());
        // The command is logged as a tool call that finished, and it was asked about first.
        assert!(seen.has_update("tool_call"));
        assert!(seen.has_update("tool_call_update"));
        let asks = seen.asks.lock().unwrap().clone();
        assert_eq!(asks.len(), 1);
        assert_eq!(asks[0]["kind"], "execute");
        assert_eq!(asks[0]["toolCallId"], "c1");

        // Another command, which the client refuses: Codex hears `decline`.
        let done = cx
            .send_request(prompt(&session, "run:rm -rf x"))
            .block_task()
            .await?;
        assert_eq!(stop_reason(&done), "end_turn");
        assert!(seen.text().contains("decision: decline"), "{}", seen.text());
        Ok(())
    })
    .await;
}

#[tokio::test]
async fn cancel_ends_the_running_turn_and_the_session_stays() {
    use_fake_codex();
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_owned();
    with_agent(
        &ADAPTER,
        |_| true,
        async move |cx, seen| {
            initialize(&cx).await;
            let session = new_session(&cx, &cwd).await;
            let turn = cx.send_request(prompt(&session, "hang")).block_task();
            let cancel = async {
                seen.wait_for_text("working").await;
                cx.send_notification(CancelNotification::new(session.clone()))
            };
            let (done, cancelled) = tokio::join!(turn, cancel);
            cancelled?;
            assert_eq!(stop_reason(&done?), "cancelled");
            // The session takes another turn.
            let again = cx
                .send_request(prompt(&session, "again"))
                .block_task()
                .await?;
            assert_eq!(stop_reason(&again), "end_turn");
            Ok(())
        },
    )
    .await;
}

#[tokio::test]
async fn a_steering_message_joins_the_running_turn_and_an_idle_one_asks_for_a_prompt() {
    use_fake_codex();
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_owned();
    with_agent(
        &ADAPTER,
        |_| true,
        async move |cx, seen| {
            initialize(&cx).await;
            let session = new_session(&cx, &cwd).await;
            let steer = |text: &str| {
                let params =
                    json!({"sessionId": session, "prompt": [{"type": "text", "text": text}]});
                UntypedMessage::new("_session/steering", params)
            };
            let idle = cx.send_request(steer("early")?).block_task().await?;
            assert_eq!(idle["outcome"], "promptRequired");

            let turn = cx.send_request(prompt(&session, "steerable")).block_task();
            let send = async {
                seen.wait_for_text("working").await;
                cx.send_request(steer("more")?).block_task().await
            };
            let (done, reply) = tokio::join!(turn, send);
            assert_eq!(reply?["outcome"], "injected");
            assert_eq!(stop_reason(&done?), "end_turn");
            assert!(seen.text().contains("steered: more"), "{}", seen.text());
            Ok(())
        },
    )
    .await;
}

#[tokio::test]
async fn a_usage_limit_is_an_error_marked_as_a_rate_limit() {
    use_fake_codex();
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_owned();
    with_agent(
        &ADAPTER,
        |_| true,
        async move |cx, _| {
            initialize(&cx).await;
            let session = new_session(&cx, &cwd).await;
            let error = cx
                .send_request(prompt(&session, "limit"))
                .block_task()
                .await
                .unwrap_err();
            assert!(error.message.contains("usage limit"), "{}", error.message);
            let data = error.data.unwrap();
            assert_eq!(data["errorKind"], "rate_limit");
            Ok(())
        },
    )
    .await;
}
