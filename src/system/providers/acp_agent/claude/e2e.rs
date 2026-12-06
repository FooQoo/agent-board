//! `agboard acp claude` end to end over the in-memory channel, against the fake `claude`.

use agent_client_protocol::UntypedMessage;
use agent_client_protocol::v1::schema::{
    CancelNotification, NewSessionRequest, ResumeSessionRequest, SetSessionModeRequest,
};
use serde_json::{Value, json};

use super::ADAPTER;
use crate::system::providers::acp_agent::tests::{
    fixture, initialize, new_session, prompt, stop_reason, with_agent,
};

fn use_fake_claude() {
    // SAFETY: nextest runs each test in its own process.
    unsafe { std::env::set_var(crate::env_name!("CLAUDE_PATH"), fixture("fake_claude.py")) };
}

/// The client's policy of these tests: commands that start with `cargo` are allowed.
fn cargo_only(call: &Value) -> bool {
    call["rawInput"]["command"]
        .as_str()
        .is_some_and(|c| c.starts_with("cargo"))
}

fn steer(session: &str, text: &str) -> UntypedMessage {
    let params = json!({"sessionId": session, "prompt": [{"type": "text", "text": text}]});
    UntypedMessage::new("_session/steering", params).unwrap()
}

#[tokio::test]
async fn a_new_session_has_the_id_the_cli_was_given_and_runs_a_turn() {
    use_fake_claude();
    let log = tempfile::NamedTempFile::new().unwrap();
    // SAFETY: as above.
    unsafe { std::env::set_var("FAKE_CLAUDE_LOG", log.path()) };
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_owned();
    let path = log.path().to_owned();
    with_agent(
        &ADAPTER,
        |_| true,
        async move |cx, seen| {
            initialize(&cx).await;
            let session = new_session(&cx, &cwd).await;
            assert_eq!(session.len(), 36);
            let done = cx.send_request(prompt(&session, "hi")).block_task().await?;
            assert_eq!(stop_reason(&done), "end_turn");
            assert_eq!(seen.text(), "echo: hi");
            let sent = std::fs::read_to_string(&path).unwrap();
            let args: Vec<String> = serde_json::from_str(sent.lines().next().unwrap()).unwrap();
            let at = args.iter().position(|a| a == "--session-id").unwrap();
            assert_eq!(args[at + 1], session);
            assert!(args.iter().any(|a| a == "--permission-prompt-tool"));
            Ok(())
        },
    )
    .await;
}

#[tokio::test]
async fn an_approval_goes_to_the_client_and_its_decision_back_to_claude() {
    use_fake_claude();
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_owned();
    with_agent(&ADAPTER, cargo_only, async move |cx, seen| {
        initialize(&cx).await;
        let session = new_session(&cx, &cwd).await;
        let done = cx
            .send_request(prompt(&session, "run:cargo test"))
            .block_task()
            .await?;
        assert_eq!(stop_reason(&done), "end_turn");
        assert!(seen.text().contains("decision: allow"), "{}", seen.text());
        let asks = seen.asks.lock().unwrap().clone();
        assert_eq!(asks.len(), 1);
        assert_eq!(asks[0]["kind"], "execute");
        assert_eq!(asks[0]["toolCallId"], "tu1");
        assert_eq!(asks[0]["_meta"]["claudeCode"]["toolName"], "Bash");

        cx.send_request(prompt(&session, "run:rm -rf x"))
            .block_task()
            .await?;
        assert!(seen.text().contains("decision: deny"), "{}", seen.text());
        // An edit is a request of the kind `edit`; this client refuses it.
        cx.send_request(prompt(&session, "edit"))
            .block_task()
            .await?;
        let asks = seen.asks.lock().unwrap().clone();
        assert_eq!(asks[2]["kind"], "edit");
        assert_eq!(asks[2]["_meta"]["claudeCode"]["toolName"], "Write");
        Ok(())
    })
    .await;
}

#[tokio::test]
async fn cancel_a_note_and_a_question_that_waits_for_an_answer() {
    use_fake_claude();
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_owned();
    with_agent(
        &ADAPTER,
        |_| true,
        async move |cx, seen| {
            initialize(&cx).await;
            let session = new_session(&cx, &cwd).await;
            let idle = cx
                .send_request(steer(&session, "early"))
                .block_task()
                .await?;
            assert_eq!(idle["outcome"], "promptRequired");

            // A running turn is cancelled and the session takes another.
            let turn = cx.send_request(prompt(&session, "hang")).block_task();
            let cancel = async {
                seen.wait_for_text("working").await;
                cx.send_notification(CancelNotification::new(session.clone()))
            };
            let (done, cancelled) = tokio::join!(turn, cancel);
            cancelled?;
            assert_eq!(stop_reason(&done?), "cancelled");

            // A note joins a running turn.
            let turn = cx.send_request(prompt(&session, "hang")).block_task();
            let note = async {
                seen.wait_for_text("working").await;
                cx.send_request(steer(&session, "more")).block_task().await
            };
            let (done, reply) = tokio::join!(turn, note);
            assert_eq!(reply?["outcome"], "injected");
            assert_eq!(stop_reason(&done?), "end_turn");
            assert!(seen.text().contains("steered: more"), "{}", seen.text());

            // A tool call that waits for an answer keeps the turn open until the answer comes.
            let turn = cx.send_request(prompt(&session, "ask")).block_task();
            let answer = async {
                while !seen.has_update("tool_call") {
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
                cx.send_request(steer(&session, "blue")).block_task().await
            };
            let (done, reply) = tokio::join!(turn, answer);
            assert_eq!(reply?["outcome"], "injected");
            assert_eq!(stop_reason(&done?), "end_turn");
            assert!(seen.text().contains("got: blue"), "{}", seen.text());
            Ok(())
        },
    )
    .await;
}

#[tokio::test]
async fn a_usage_limit_is_an_error_marked_as_a_rate_limit() {
    use_fake_claude();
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
            assert!(
                error.message.contains("hit your limit"),
                "{}",
                error.message
            );
            let data = error.data.unwrap();
            assert_eq!(data["errorKind"], "rate_limit");
            assert_eq!(data["rateLimit"]["resetsAt"], 4_000_000_000_i64);
            Ok(())
        },
    )
    .await;
}

#[tokio::test]
async fn a_saved_session_is_resumed_and_the_mode_reaches_the_cli() {
    use_fake_claude();
    let log = tempfile::NamedTempFile::new().unwrap();
    // SAFETY: as above.
    unsafe { std::env::set_var("FAKE_CLAUDE_LOG", log.path()) };
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_owned();
    let path = log.path().to_owned();
    with_agent(
        &ADAPTER,
        |_| true,
        async move |cx, _| {
            initialize(&cx).await;
            cx.send_request(ResumeSessionRequest::new("SAVED".to_owned(), &cwd))
                .block_task()
                .await?;
            cx.send_request(SetSessionModeRequest::new("SAVED".to_owned(), "plan"))
                .block_task()
                .await?;
            let bad = SetSessionModeRequest::new("SAVED".to_owned(), "yolo");
            assert!(cx.send_request(bad).block_task().await.is_err());
            // The CLI reads its input a moment later: wait until it has logged the mode.
            for _ in 0..250 {
                let sent = std::fs::read_to_string(&path).unwrap_or_default();
                if sent.contains("set_permission_mode") {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            Ok(())
        },
    )
    .await;
    let sent = std::fs::read_to_string(log.path()).unwrap();
    let args: Vec<String> = serde_json::from_str(sent.lines().next().unwrap()).unwrap();
    let at = args.iter().position(|a| a == "--resume").unwrap();
    assert_eq!(args[at + 1], "SAVED");
    assert!(sent.contains("set_permission_mode"), "{sent}");
}

#[tokio::test]
async fn a_missing_claude_is_a_clear_error() {
    // SAFETY: as above.
    unsafe { std::env::set_var(crate::env_name!("CLAUDE_PATH"), "/nonexistent/claude") };
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_owned();
    with_agent(
        &ADAPTER,
        |_| true,
        async move |cx, _| {
            initialize(&cx).await;
            let error = cx
                .send_request(NewSessionRequest::new(&cwd))
                .block_task()
                .await
                .unwrap_err();
            assert!(error.message.contains("was not found"), "{}", error.message);
            Ok(())
        },
    )
    .await;
}
