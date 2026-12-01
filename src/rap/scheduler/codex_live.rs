//! A live Codex session: `codex app-server --listen stdio://` speaks JSON-RPC lines on stdio.
//! The worker is its client. It opens a thread (or resumes the saved one), starts the first
//! turn with the instruction, and steers the running turn when a note arrives
//! (`turn/steer` with the turn it expects, or a new `turn/start` when no turn runs). Its
//! stdout is the per-attempt log file, which the usual follower reads: the replies to our
//! requests and the turn notifications are picked out of it here.
//!
//! The protocol is marked experimental by Codex, so every failure to open a session ends the
//! child (the attempt is retried) and every failure to deliver leaves the note for the hook.

use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::codex_network;
use super::idle::close_when_idle;
use super::live::{Dialect, LiveError, LiveHub, LiveInput, now_millis};
use super::output::Observed;
use super::providers::ProviderCommand;
use super::runner::LaunchRequest;
use crate::rap::worktree::sandbox::git_writable_roots;

/// How long to wait for the reply to one request.
const REPLY_WAIT: Duration = Duration::from_secs(20);

/// How long a note waits for the session to finish opening.
const READY_WAIT: Duration = Duration::from_secs(30);

pub(super) fn command(request: &LaunchRequest) -> ProviderCommand {
    // The global `-c` goes before the subcommand; it sets subagents: on for an epic's session,
    // off otherwise.
    let mut args = super::subagents::codex_flags(request);
    args.extend(["app-server".into(), "--listen".into(), "stdio://".into()]);
    ProviderCommand {
        program: "codex".into(),
        args,
    }
}

/// Pick the replies and the turn events out of one line of the app-server's output.
pub(super) fn track(observed: &Observed, line: &str) {
    if !line.contains("\"id\":")
        && !line.contains("\"turn/")
        && !line.contains("\"thread/started\"")
    {
        return;
    }
    let Ok(value) = serde_json::from_str::<Value>(line) else {
        return;
    };
    if let Some(id) = value.get("id").and_then(Value::as_i64)
        && value.get("method").is_none()
    {
        observed
            .rpc_replies
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, value);
        return;
    }
    let method = value.get("method").and_then(Value::as_str);
    if matches!(method, Some("turn/started" | "turn/completed"))
        && !of_parent_thread(observed, &value["params"])
    {
        return;
    }
    let turn_id = value["params"]["turn"]["id"].as_str().map(str::to_owned);
    match method {
        Some("turn/started") => {
            *observed
                .current_turn
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = turn_id;
            observed.turn_active.store(true, Ordering::SeqCst);
        }
        Some("turn/completed") => {
            observed.turn_active.store(false, Ordering::SeqCst);
            observed.turns_ended.fetch_add(1, Ordering::SeqCst);
        }
        _ => return,
    }
    observed
        .last_turn_event_ms
        .store(now_millis(), Ordering::SeqCst);
}

/// Whether a turn event belongs to the session's own thread rather than to a subagent's.
/// A subagent runs on a thread of its own, and its turns carry the parent's turn as their
/// `rootTurnId`; only the parent's turns start and end the run.
fn of_parent_thread(observed: &Observed, params: &Value) -> bool {
    let turn = &params["turn"];
    if let (Some(id), Some(root)) = (turn["id"].as_str(), turn["rootTurnId"].as_str())
        && id != root
    {
        return false;
    }
    match (params["threadId"].as_str(), observed.native_id()) {
        (Some(thread), Some(parent)) => thread == parent,
        _ => true,
    }
}

/// The JSON-RPC conversation with one app-server.
struct CodexDialect {
    observed: Observed,
    thread_id: Mutex<Option<String>>,
    ready: AtomicBool,
    next_id: AtomicI64,
}

impl CodexDialect {
    /// Send a request and wait for its reply: the `result`, or the error's message.
    fn request(&self, input: &LiveInput, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        input
            .write_line(&line.to_string())
            .map_err(|e| e.to_string())?;
        let end = Instant::now() + REPLY_WAIT;
        while Instant::now() < end {
            let reply = self
                .observed
                .rpc_replies
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&id);
            if let Some(reply) = reply {
                return match reply.get("error") {
                    Some(error) => Err(error["message"].as_str().unwrap_or("error").to_owned()),
                    None => Ok(reply["result"].clone()),
                };
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Err(format!("no reply to {method}"))
    }

    fn thread(&self) -> Result<String, LiveError> {
        let end = Instant::now() + READY_WAIT;
        while !self.ready.load(Ordering::SeqCst) {
            if Instant::now() > end {
                return Err(LiveError::NotReady);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.thread_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or(LiveError::NotReady)
    }

    fn start_turn(&self, input: &LiveInput, thread: &str, text: &str) -> Result<(), LiveError> {
        self.request(
            input,
            "turn/start",
            json!({"threadId": thread, "input": [{"type": "text", "text": text}]}),
        )
        .map(|_| ())
        .map_err(|_| LiveError::Closed)
    }
}

impl Dialect for CodexDialect {
    fn send_user(&self, input: &LiveInput, text: &str) -> Result<(), LiveError> {
        let thread = self.thread()?;
        let turn = self
            .observed
            .current_turn
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .filter(|_| self.observed.turn_active.load(Ordering::SeqCst));
        if let Some(turn) = turn {
            let steered = self.request(
                input,
                "turn/steer",
                json!({
                    "threadId": thread,
                    "expectedTurnId": turn,
                    "input": [{"type": "text", "text": text}],
                }),
            );
            if steered.is_ok() {
                return Ok(());
            }
            // The turn ended just before the steer arrived: the message starts the next one.
        }
        self.start_turn(input, &thread, text)
    }

    fn interrupt(&self, input: &LiveInput) -> Result<(), LiveError> {
        let thread = self.thread()?;
        let turn = self
            .observed
            .current_turn
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        match turn.filter(|_| self.observed.turn_active.load(Ordering::SeqCst)) {
            Some(turn) => self
                .request(
                    input,
                    "turn/interrupt",
                    json!({"threadId": thread, "turnId": turn}),
                )
                .map(|_| ())
                .map_err(|_| LiveError::Closed),
            None => Ok(()),
        }
    }
}

/// Open the session: initialize, start (or resume) the thread, and start the first turn with
/// `prompt`. The thread id is reported as the session's id.
fn open(dialect: &CodexDialect, input: &LiveInput, request: &LaunchRequest, prompt: &str) -> bool {
    let init =
        json!({"clientInfo": {"name": "rap", "title": "rap", "version": "0"}, "capabilities": {}});
    if dialect.request(input, "initialize", init).is_err() {
        return false;
    }
    if input
        .write_line(&json!({"jsonrpc": "2.0", "method": "initialized"}).to_string())
        .is_err()
    {
        return false;
    }
    let workspace = request.claim.workspace.to_string_lossy().into_owned();
    // A card's git worktree commits into the main repository's git folders, which the sandbox
    // must be told it may write; a session that may publish also gets the network.
    let roots = git_writable_roots(&request.claim.workspace);
    let config = codex_network::live_config(request.claim.phase, &roots);
    let started = match &request.claim.native_id {
        Some(id) => dialect.request(
            input,
            "thread/resume",
            json!({"threadId": id, "cwd": workspace, "sandbox": "workspace-write", "approvalPolicy": "never", "config": config}),
        ),
        None => dialect.request(
            input,
            "thread/start",
            json!({"cwd": workspace, "sandbox": "workspace-write", "approvalPolicy": "never", "config": config}),
        ),
    };
    let Some(thread) = started
        .ok()
        .and_then(|r| r["thread"]["id"].as_str().map(str::to_owned))
    else {
        return false;
    };
    dialect.observed.report_native_id(thread.clone());
    *dialect.thread_id.lock().unwrap_or_else(|e| e.into_inner()) = Some(thread.clone());
    if dialect.start_turn(input, &thread, prompt).is_err() {
        return false;
    }
    dialect.ready.store(true, Ordering::SeqCst);
    true
}

/// Take the child's stdin, register the session, and open it on a thread of its own, which then
/// closes stdin when the turns are over. A session that cannot be opened ends the child.
pub(super) fn attach(
    child: &mut Child,
    request: &LaunchRequest,
    prompt: &str,
    hub: &LiveHub,
    observed: Observed,
    done: Arc<AtomicBool>,
) -> Option<std::thread::JoinHandle<()>> {
    let dialect = Arc::new(CodexDialect {
        observed: observed.clone(),
        thread_id: Mutex::new(None),
        ready: AtomicBool::new(false),
        next_id: AtomicI64::new(1),
    });
    let input = LiveInput::new(child.stdin.take()?, dialect.clone());
    let process = super::idle::Process::of(child.id());
    hub.register(request.claim.work_id.0, input.clone());
    let request = request.clone();
    let prompt = prompt.to_owned();
    Some(std::thread::spawn(move || {
        if !open(&dialect, &input, &request, &prompt) {
            input.close();
            return;
        }
        close_when_idle(&input, &observed, &done, &process);
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_and_turn_events_are_picked_out_of_the_output() {
        let observed = Observed::default();
        track(&observed, r#"{"id":3,"result":{"turn":{"id":"t1"}}}"#);
        track(
            &observed,
            r#"{"method":"mcpServer/startupStatus/updated","params":{"id":"x"}}"#,
        );
        assert!(!observed.turn_active.load(Ordering::SeqCst));
        assert_eq!(
            observed.rpc_replies.lock().unwrap()[&3]["result"]["turn"]["id"],
            "t1"
        );
        track(
            &observed,
            r#"{"method":"turn/started","params":{"threadId":"a","turn":{"id":"t1"}}}"#,
        );
        assert!(observed.turn_active.load(Ordering::SeqCst));
        assert_eq!(observed.current_turn.lock().unwrap().as_deref(), Some("t1"));
        assert!(!observed.turn_finished());
        track(
            &observed,
            r#"{"method":"turn/completed","params":{"threadId":"a","turn":{"id":"t1"}}}"#,
        );
        assert!(observed.turn_finished());
        assert_eq!(observed.turns_ended(), 1);
        // A reply with an error is kept too.
        track(
            &observed,
            r#"{"id":4,"error":{"code":-32600,"message":"no active turn"}}"#,
        );
        assert_eq!(
            observed.rpc_replies.lock().unwrap()[&4]["error"]["message"],
            "no active turn"
        );
    }

    #[test]
    fn a_subagents_turns_do_not_start_or_end_the_run() {
        // Lines cut from a real app-server log: the parent's turn, then a subagent's turn on a
        // thread of its own, whose `rootTurnId` is the parent's turn.
        let parent_started = r#"{"method":"turn/started","params":{"threadId":"01a22f10-a217-7451-9639-c14a2f8f06f1","turn":{"id":"01a22f10-a44c-7230-a61e-8ba366e8c016","rootTurnId":"01a22f10-a44c-7230-a61e-8ba366e8c016","items":[],"itemsView":"notLoaded","status":"inProgress","error":null,"startedAt":1796085949,"completedAt":null,"durationMs":null}},"emittedAtMs":1796085949863}"#;
        let child_started = r#"{"method":"turn/started","params":{"threadId":"01a22f10-e45c-7a80-872e-aa5e4cded7b9","turn":{"id":"01a22f10-e4a1-7003-9be1-0416cabde683","rootTurnId":"01a22f10-a44c-7230-a61e-8ba366e8c016","items":[],"itemsView":"notLoaded","status":"inProgress","error":null,"startedAt":1796085965,"completedAt":null,"durationMs":null}},"emittedAtMs":1796085965992}"#;
        let child_completed = r#"{"method":"turn/completed","params":{"threadId":"01a22f10-e45c-7a80-872e-aa5e4cded7b9","turn":{"id":"01a22f10-e4a1-7003-9be1-0416cabde683","rootTurnId":"01a22f10-a44c-7230-a61e-8ba366e8c016","items":[],"itemsView":"summary","status":"completed","error":null,"startedAt":1796085965,"completedAt":1796086155,"durationMs":189781}}}"#;
        let parent_completed = r#"{"method":"turn/completed","params":{"threadId":"01a22f10-a217-7451-9639-c14a2f8f06f1","turn":{"id":"01a22f10-a44c-7230-a61e-8ba366e8c016","rootTurnId":"01a22f10-a44c-7230-a61e-8ba366e8c016","items":[],"itemsView":"summary","status":"completed","error":null}}}"#;
        let parent_turn = "01a22f10-a44c-7230-a61e-8ba366e8c016";

        // Told apart by the parent's thread id, and without it by the root turn.
        for known_thread in [Some("01a22f10-a217-7451-9639-c14a2f8f06f1"), None] {
            let observed = Observed::default();
            if let Some(thread) = known_thread {
                observed.report_native_id(thread.to_owned());
            }
            track(&observed, parent_started);
            track(&observed, child_started);
            assert_eq!(
                observed.current_turn.lock().unwrap().as_deref(),
                Some(parent_turn)
            );
            track(&observed, child_completed);
            assert!(!observed.turn_finished());
            assert_eq!(observed.turns_ended(), 0);
            track(&observed, parent_completed);
            assert!(observed.turn_finished());
            assert_eq!(observed.turns_ended(), 1);
        }
    }

    #[test]
    fn the_command_is_the_app_server_on_stdio() {
        use crate::rap::{AttemptId, SessionId, WorkId};
        let request = LaunchRequest {
            claim: super::super::Claim {
                work_id: WorkId(1),
                session_id: SessionId(1),
                attempt_id: AttemptId(1),
                epoch: 1,
                phase: crate::rap::SessionPhase::Execution,
                provider: super::super::Provider::Codex,
                workspace: std::path::PathBuf::from("/tmp"),
                contract_id: None,
                native_id: None,
            },
            contract_document: None,
            is_direct_execution: true,
            connection_secret: None,
        };
        let c = command(&request);
        assert_eq!(c.program, "codex");
        assert_eq!(
            c.args,
            [
                "-c",
                "features.multi_agent=false",
                "-c",
                "features.multi_agent_v2=false",
                "app-server",
                "--listen",
                "stdio://"
            ]
        );
    }
}
