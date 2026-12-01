//! Live input to a session the board started. The child is an ACP agent whose stdin stays
//! open: the client (`acp::client`) turns a message into a prompt or a steer and an interrupt
//! into a cancel, and the worker only keeps the pipe. A message sent while a turn runs joins
//! that turn, so delivery is never counted by turn ends.
//!
//! The process ends when its stdin closes and no background task runs, so a closer thread
//! closes stdin once a turn has ended and nothing was written for a quiet period. A process
//! that is still there `IDLE_END_GRACE` after its last turn ended (a background task or a
//! stuck tool keeps it) has nothing left to do, so the closer stops it and the run counts as
//! finished: otherwise it would hold its session slot for as long as it lives. A session that
//! waits for an answer is mid-turn (its question is a running tool call), so it is never cut.

use std::collections::HashMap;
use std::io::Write;
use std::process::ChildStdin;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::output::Observed;

pub(super) fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

#[derive(Debug, PartialEq, Eq)]
pub enum LiveError {
    /// No live session for the work item: it was not started live, has ended, or the server
    /// restarted since it started.
    NoSession,
    /// Its input is closed, or the write failed.
    Closed,
    /// The session has not finished starting (the agent is still opening it).
    NotReady,
}

impl std::fmt::Display for LiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSession => f.write_str("no live session"),
            Self::Closed => f.write_str("the session no longer takes input"),
            Self::NotReady => f.write_str("the session has not started yet"),
        }
    }
}

/// How a provider takes a user message and an interrupt over the child's stdin.
pub(super) trait Dialect: Send + Sync {
    fn send_user(&self, input: &LiveInput, text: &str) -> Result<(), LiveError>;
    fn interrupt(&self, input: &LiveInput) -> Result<(), LiveError>;
}

/// The write end of a live child's stdin.
pub struct LiveInput {
    writer: Mutex<Option<ChildStdin>>,
    pub(super) last_write_ms: AtomicI64,
    dialect: Arc<dyn Dialect>,
}

impl LiveInput {
    pub(super) fn new(stdin: ChildStdin, dialect: Arc<dyn Dialect>) -> Arc<Self> {
        Arc::new(Self {
            writer: Mutex::new(Some(stdin)),
            last_write_ms: AtomicI64::new(now_millis()),
            dialect,
        })
    }

    pub(super) fn write_line(&self, line: &str) -> Result<(), LiveError> {
        let mut writer = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        let stdin = writer.as_mut().ok_or(LiveError::Closed)?;
        super::record::tee_in(line);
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

    pub(super) fn register(&self, work_id: i64, input: Arc<LiveInput>) {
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
        let input = self.input(work_id)?;
        input.dialect.clone().send_user(&input, text)
    }

    /// Interrupt the running turn; the session stays and accepts the next message.
    pub fn interrupt(&self, work_id: i64) -> Result<(), LiveError> {
        let input = self.input(work_id)?;
        input.dialect.clone().interrupt(&input)
    }

    /// Close the session's input: the child ends after its current turn unless a background
    /// task keeps it alive.
    pub fn close(&self, work_id: i64) -> Result<(), LiveError> {
        self.input(work_id)?.close();
        Ok(())
    }
}

impl Observed {
    /// Whether a turn has ended, no turn runs, and neither an event nor a write happened for
    /// `quiet`: the moment stdin can close without cutting a message off.
    pub(super) fn quiet_since_turn_end(&self, input: &LiveInput, quiet: Duration) -> bool {
        let quiet_ms = i64::try_from(quiet.as_millis()).unwrap_or(i64::MAX);
        let idle_since = self
            .last_turn_event_ms()
            .max(input.last_write_ms.load(Ordering::SeqCst));
        self.turn_finished() && now_millis() - idle_since >= quiet_ms
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A dialect that writes the kind of the request as one line, so a test sees the order.
    pub(crate) struct LineDialect;

    impl Dialect for LineDialect {
        fn send_user(&self, input: &LiveInput, text: &str) -> Result<(), LiveError> {
            input.write_line(&format!("user {text}"))
        }

        fn interrupt(&self, input: &LiveInput) -> Result<(), LiveError> {
            input.write_line("interrupt")
        }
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
        let input = LiveInput::new(child.stdin.take().unwrap(), Arc::new(LineDialect));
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
        assert_eq!(
            received.lines().collect::<Vec<_>>(),
            ["user first", "interrupt", "user after the interrupt"]
        );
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
        let input = LiveInput::new(child.stdin.take().unwrap(), Arc::new(LineDialect));
        let quiet = Duration::from_millis(150);
        // No turn has ended yet.
        std::thread::sleep(quiet * 2);
        assert!(!observed.quiet_since_turn_end(&input, quiet));
        observed.start_turn();
        observed.end_turn();
        // A turn just ended: not quiet yet.
        assert!(!observed.quiet_since_turn_end(&input, quiet));
        std::thread::sleep(quiet * 2);
        assert!(observed.quiet_since_turn_end(&input, quiet));
        // A message starts another turn: the quiet period starts again, and a running turn
        // is never cut off.
        input.write_line("more").unwrap();
        assert!(!observed.quiet_since_turn_end(&input, quiet));
        observed.start_turn();
        std::thread::sleep(quiet * 2);
        assert!(!observed.quiet_since_turn_end(&input, quiet));
        observed.end_turn();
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
