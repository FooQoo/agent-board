//! Live input to a Claude Code session the board started. The child runs with
//! `--input-format stream-json`: its stdin stays open and the worker writes one JSON line per
//! message. Its output still goes to a log file. A message sent while a turn runs joins that
//! turn (the provider gives one `result` for both), so delivery is never counted by results.
//!
//! The process ends when its stdin closes and no background task runs, so a closer thread
//! closes stdin once a turn has ended and nothing was written for a quiet period.

use std::collections::HashMap;
use std::io::Write;
use std::process::{Child, ChildStdin};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::output::Observed;
use super::providers::{ProviderCommand, build_provider_command};
use super::runner::LaunchRequest;

pub(super) fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// How long after the end of a turn, and after the last write, stdin stays open for a
/// message that starts another turn.
pub(super) const QUIET: Duration = Duration::from_secs(2);

#[derive(Debug, PartialEq, Eq)]
pub enum LiveError {
    /// No live session for the work item: it was not started live, has ended, or the server
    /// restarted since it started.
    NoSession,
    /// Its input is closed, or the write failed.
    Closed,
}

impl std::fmt::Display for LiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSession => f.write_str("no live session"),
            Self::Closed => f.write_str("the session no longer takes input"),
        }
    }
}

/// The write end of a live child's stdin.
pub struct LiveInput {
    writer: Mutex<Option<ChildStdin>>,
    last_write_ms: AtomicI64,
}

impl LiveInput {
    fn new(stdin: ChildStdin) -> Arc<Self> {
        Arc::new(Self {
            writer: Mutex::new(Some(stdin)),
            last_write_ms: AtomicI64::new(now_millis()),
        })
    }

    fn write_line(&self, line: &str) -> Result<(), LiveError> {
        let mut writer = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        let stdin = writer.as_mut().ok_or(LiveError::Closed)?;
        let wrote = stdin
            .write_all(line.as_bytes())
            .and_then(|()| stdin.write_all(b"\n"))
            .and_then(|()| stdin.flush());
        match wrote {
            Ok(()) => {
                self.last_write_ms.store(now_millis(), Ordering::SeqCst);
                Ok(())
            }
            Err(_) => {
                *writer = None;
                Err(LiveError::Closed)
            }
        }
    }

    /// Close stdin: the process ends after its current turn when no background task runs.
    pub fn close(&self) {
        *self.writer.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// The JSON line that sends `text` as a user message.
pub fn user_message(text: &str) -> String {
    serde_json::json!({"type": "user", "message": {"role": "user", "content": text}}).to_string()
}

/// The JSON line that interrupts the running turn and keeps the session.
pub fn interrupt_request(request_id: &str) -> String {
    serde_json::json!({
        "type": "control_request",
        "request_id": request_id,
        "request": {"subtype": "interrupt"},
    })
    .to_string()
}

/// The live sessions of the server, by work item. Shared between the worker that starts the
/// children and the handlers that deliver notes to them.
#[derive(Clone, Default)]
pub struct LiveHub {
    inputs: Arc<Mutex<HashMap<i64, Arc<LiveInput>>>>,
}

impl LiveHub {
    fn input(&self, work_id: i64) -> Result<Arc<LiveInput>, LiveError> {
        self.inputs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&work_id)
            .cloned()
            .ok_or(LiveError::NoSession)
    }

    fn register(&self, work_id: i64, input: Arc<LiveInput>) {
        self.inputs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(work_id, input);
    }

    pub(super) fn remove(&self, work_id: i64) {
        self.inputs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&work_id);
    }

    /// Whether the work item has a live session that still takes input.
    pub fn is_live(&self, work_id: i64) -> bool {
        self.input(work_id)
            .is_ok_and(|i| i.writer.lock().unwrap_or_else(|e| e.into_inner()).is_some())
    }

    /// Send `text` to the session as a user message.
    pub fn send_user(&self, work_id: i64, text: &str) -> Result<(), LiveError> {
        self.input(work_id)?.write_line(&user_message(text))
    }

    /// Interrupt the running turn; the session stays and accepts the next message.
    pub fn interrupt(&self, work_id: i64) -> Result<(), LiveError> {
        self.input(work_id)?
            .write_line(&interrupt_request(&format!("agpj-{}", now_millis())))
    }
}

/// The command of a live Claude Code run: the usual one without the prompt argument, with
/// stream-json input. The prompt is the first message on stdin.
pub fn build_live_command(request: &LaunchRequest) -> ProviderCommand {
    let mut command = build_provider_command(request, "");
    command.args.pop();
    let at = command
        .args
        .iter()
        .position(|a| a == "--output-format")
        .unwrap_or(command.args.len());
    command.args.splice(
        at..at,
        ["--input-format".to_owned(), "stream-json".to_owned()],
    );
    command
}

/// Take the child's stdin, send the first message, register the session, and start the closer.
/// Returns the closer thread, joined when the child has exited.
pub(super) fn attach(
    child: &mut Child,
    first_message: &str,
    hub: &LiveHub,
    work_id: i64,
    observed: Observed,
    done: Arc<AtomicBool>,
) -> Option<std::thread::JoinHandle<()>> {
    let input = LiveInput::new(child.stdin.take()?);
    input.write_line(&user_message(first_message)).ok()?;
    hub.register(work_id, input.clone());
    Some(std::thread::spawn(move || {
        while !done.load(Ordering::SeqCst) {
            if observed.quiet_since_turn_end(&input, QUIET) {
                input.close();
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }))
}

impl Observed {
    /// Whether a turn has ended, no turn runs, and neither an event nor a write happened for
    /// `quiet`: the moment stdin can close without cutting a message off.
    fn quiet_since_turn_end(&self, input: &LiveInput, quiet: Duration) -> bool {
        let quiet_ms = i64::try_from(quiet.as_millis()).unwrap_or(i64::MAX);
        let idle_since = self
            .last_turn_event_ms()
            .max(input.last_write_ms.load(Ordering::SeqCst));
        self.turn_finished() && now_millis() - idle_since >= quiet_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_user_message_and_an_interrupt_are_single_json_lines() {
        let line = user_message("Use the new API.\nKeep it small.");
        assert!(!line.contains('\n'));
        let value: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["type"], "user");
        assert_eq!(value["message"]["role"], "user");
        assert_eq!(
            value["message"]["content"],
            "Use the new API.\nKeep it small."
        );
        let value: serde_json::Value = serde_json::from_str(&interrupt_request("r1")).unwrap();
        assert_eq!(value["type"], "control_request");
        assert_eq!(value["request_id"], "r1");
        assert_eq!(value["request"]["subtype"], "interrupt");
    }

    #[test]
    fn messages_and_an_interrupt_reach_the_child_and_closing_ends_it() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("received.txt");
        let mut child = std::process::Command::new("sh")
            .arg("-c")
            .arg(format!("cat > {}", out.display()))
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let hub = LiveHub::default();
        let input = LiveInput::new(child.stdin.take().unwrap());
        hub.register(7, input);
        assert!(hub.is_live(7));
        hub.send_user(7, "first").unwrap();
        hub.interrupt(7).unwrap();
        hub.send_user(7, "after the interrupt").unwrap();
        hub.input(7).unwrap().close();
        assert!(!hub.is_live(7));
        assert_eq!(hub.send_user(7, "late"), Err(LiveError::Closed));
        assert!(child.wait().unwrap().success());
        let received = std::fs::read_to_string(&out).unwrap();
        let kinds: Vec<String> = received
            .lines()
            .map(|l| {
                let v: serde_json::Value = serde_json::from_str(l).unwrap();
                v["type"].as_str().unwrap().to_owned()
            })
            .collect();
        assert_eq!(kinds, ["user", "control_request", "user"]);
        hub.remove(7);
        assert_eq!(hub.send_user(7, "x"), Err(LiveError::NoSession));
    }

    #[test]
    fn stdin_closes_only_after_a_turn_ended_and_the_input_was_quiet() {
        let observed = Observed::default();
        let mut child = std::process::Command::new("cat")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let input = LiveInput::new(child.stdin.take().unwrap());
        let quiet = Duration::from_millis(150);
        let init = r#"{"type":"system","subtype":"init","session_id":"s"}"#;
        let result = r#"{"type":"result","subtype":"success","session_id":"s"}"#;
        // No turn has ended yet.
        std::thread::sleep(quiet * 2);
        assert!(!observed.quiet_since_turn_end(&input, quiet));
        observed.track_turns(init);
        observed.track_turns(result);
        // A turn just ended: not quiet yet.
        assert!(!observed.quiet_since_turn_end(&input, quiet));
        std::thread::sleep(quiet * 2);
        assert!(observed.quiet_since_turn_end(&input, quiet));
        // A message starts another turn: the quiet period starts again, and a running turn
        // is never cut off.
        input.write_line(&user_message("more")).unwrap();
        assert!(!observed.quiet_since_turn_end(&input, quiet));
        observed.track_turns(init);
        std::thread::sleep(quiet * 2);
        assert!(!observed.quiet_since_turn_end(&input, quiet));
        observed.track_turns(result);
        std::thread::sleep(quiet * 2);
        assert!(observed.quiet_since_turn_end(&input, quiet));
        input.close();
        assert!(child.wait().unwrap().success());
    }

    #[test]
    fn a_hub_without_the_session_says_so() {
        let hub = LiveHub::default();
        assert_eq!(hub.send_user(1, "x"), Err(LiveError::NoSession));
        assert_eq!(hub.interrupt(1), Err(LiveError::NoSession));
        assert!(!hub.is_live(1));
    }
}
