//! Ending a live session whose work is over. The process ends when its stdin closes and no
//! background task runs, so a closer thread closes stdin once a turn has ended and nothing was
//! written for a quiet period. A process that is still there `IDLE_END_GRACE` after its last
//! turn ended (a background task or a stuck tool keeps it) has nothing left to do, so the
//! closer stops it and the run counts as finished: otherwise it would hold its session slot for
//! as long as it lives. While the session runs a background task, it is kept for up to
//! `BACKGROUND_MAX`: the agent waits for that task. A session that waits for an answer is mid-turn (its question is a
//! running tool call), so it is never cut.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::live::{LiveInput, now_millis};
use super::output::Observed;
use crate::foundation::process::{STOP_GRACE, fingerprint_of, stop_group};

/// How long after the end of a turn, and after the last write, stdin stays open for a
/// message that starts another turn.
pub(super) const QUIET: Duration = Duration::from_secs(2);

/// How long a live process may outlive its last turn, counted from the end of that turn or the
/// close of stdin, whichever is later, before the board ends it.
pub(super) const IDLE_END_GRACE: Duration = Duration::from_secs(60);

/// How long background tasks of a live session (a CI watcher, say) may keep it past its last
/// turn. The session is kept while one runs, because the agent waits for its result; this
/// bounds a task that never ends.
pub(super) const BACKGROUND_MAX: Duration = Duration::from_secs(3 * 60 * 60);

/// The live child the closer may stop: its id and the fingerprint taken at its start.
pub(super) struct Process {
    pid: u32,
    fingerprint: String,
}

impl Process {
    pub(super) fn of(pid: u32) -> Self {
        Self {
            pid,
            fingerprint: fingerprint_of(pid),
        }
    }
}

/// Close stdin once a turn has ended and the input was quiet; then, if the child still lives
/// `IDLE_END_GRACE` after the turn ended with no new turn, end it. Stops when the child exits.
pub(super) fn close_when_idle(
    input: &LiveInput,
    observed: &Observed,
    done: &AtomicBool,
    process: &Process,
) {
    close_when_idle_with(input, observed, done, process, QUIET, IDLE_END_GRACE);
}

pub(super) fn close_when_idle_with(
    input: &LiveInput,
    observed: &Observed,
    done: &AtomicBool,
    process: &Process,
    quiet: Duration,
    grace: Duration,
) {
    let grace_ms = i64::try_from(grace.as_millis()).unwrap_or(i64::MAX);
    let background_ms = i64::try_from(BACKGROUND_MAX.as_millis()).unwrap_or(i64::MAX);
    let mut closed_ms: Option<i64> = None;
    while !done.load(Ordering::SeqCst) {
        match closed_ms {
            // Closing the input ends the agent, and the agent ends its CLI: a session that
            // runs a background task (a CI watcher, a dev server) keeps its input open until
            // the task ends, for `BACKGROUND_MAX` at most.
            None if observed.quiet_since_turn_end(input, quiet)
                && (observed.background_tasks() == 0
                    || now_millis() - observed.last_turn_event_ms() >= background_ms) =>
            {
                input.close();
                closed_ms = Some(now_millis());
            }
            Some(closed) if observed.turn_finished() => {
                let idle_since = closed.max(observed.last_turn_event_ms());
                let waited = now_millis() - idle_since;
                let waits_for_tasks = observed.background_tasks() > 0 && waited < background_ms;
                if waited >= grace_ms && !waits_for_tasks {
                    observed.idle_ended.store(true, Ordering::SeqCst);
                    stop_group(process.pid, &process.fingerprint, STOP_GRACE);
                    return;
                }
            }
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::runtime::execution::live::LiveError;
    use crate::runtime::execution::live::tests::LineDialect;

    fn spawn_sleeper() -> std::process::Child {
        use std::os::unix::process::CommandExt;
        std::process::Command::new("sleep")
            .arg("30")
            .stdin(std::process::Stdio::piped())
            .process_group(0)
            .spawn()
            .unwrap()
    }

    fn run_closer(
        input: &Arc<LiveInput>,
        observed: &Observed,
        done: &Arc<AtomicBool>,
        process: Process,
        quiet: Duration,
        grace: Duration,
    ) -> std::thread::JoinHandle<()> {
        let (input, observed, done) = (input.clone(), observed.clone(), done.clone());
        std::thread::spawn(move || {
            close_when_idle_with(&input, &observed, &done, &process, quiet, grace);
        })
    }

    #[test]
    fn a_child_that_outlives_its_last_turn_is_ended_and_counts_as_finished() {
        let observed = Observed::default();
        let mut child = spawn_sleeper();
        let input = LiveInput::new(child.stdin.take().unwrap(), Arc::new(LineDialect));
        observed.start_turn();
        observed.end_turn();
        let done = Arc::new(AtomicBool::new(false));
        let closer = run_closer(
            &input,
            &observed,
            &done,
            Process::of(child.id()),
            Duration::from_millis(100),
            Duration::from_millis(400),
        );
        // `sleep` ignores its closed stdin, so only the closer can end it.
        let status = child.wait().unwrap();
        done.store(true, Ordering::SeqCst);
        closer.join().unwrap();
        assert!(!status.success());
        assert!(observed.idle_ended.load(Ordering::SeqCst));
        assert_eq!(input.write_line("late"), Err(LiveError::Closed));
    }

    #[test]
    fn a_child_in_a_running_turn_is_never_ended() {
        let observed = Observed::default();
        let mut child = spawn_sleeper();
        let input = LiveInput::new(child.stdin.take().unwrap(), Arc::new(LineDialect));
        // A question wait is a running tool call: the turn has not ended.
        observed.start_turn();
        let done = Arc::new(AtomicBool::new(false));
        let closer = run_closer(
            &input,
            &observed,
            &done,
            Process::of(child.id()),
            Duration::from_millis(50),
            Duration::from_millis(100),
        );
        std::thread::sleep(Duration::from_millis(800));
        assert!(child.try_wait().unwrap().is_none());
        assert!(!observed.idle_ended.load(Ordering::SeqCst));
        done.store(true, Ordering::SeqCst);
        closer.join().unwrap();
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn a_child_with_a_background_task_keeps_its_input_open_until_the_task_ends() {
        let observed = Observed::default();
        let mut child = spawn_sleeper();
        let input = LiveInput::new(child.stdin.take().unwrap(), Arc::new(LineDialect));
        observed.start_turn();
        observed.background_tasks.store(1, Ordering::SeqCst);
        observed.end_turn();
        let done = Arc::new(AtomicBool::new(false));
        let closer = run_closer(
            &input,
            &observed,
            &done,
            Process::of(child.id()),
            Duration::from_millis(50),
            Duration::from_millis(100),
        );
        std::thread::sleep(Duration::from_millis(600));
        // The turn is over and the input has been quiet, but the task still runs.
        assert!(input.write_line("still open").is_ok());
        observed.background_tasks.store(0, Ordering::SeqCst);
        let status = child.wait().unwrap();
        done.store(true, Ordering::SeqCst);
        closer.join().unwrap();
        assert!(!status.success());
        assert_eq!(input.write_line("late"), Err(LiveError::Closed));
    }

    #[test]
    fn a_child_with_a_background_task_is_kept_until_the_task_ends() {
        let observed = Observed::default();
        let mut child = spawn_sleeper();
        let input = LiveInput::new(child.stdin.take().unwrap(), Arc::new(LineDialect));
        observed.start_turn();
        observed.background_tasks.store(1, Ordering::SeqCst);
        observed.end_turn();
        assert_eq!(observed.background_tasks(), 1);
        let done = Arc::new(AtomicBool::new(false));
        let closer = run_closer(
            &input,
            &observed,
            &done,
            Process::of(child.id()),
            Duration::from_millis(50),
            Duration::from_millis(100),
        );
        std::thread::sleep(Duration::from_millis(800));
        assert!(child.try_wait().unwrap().is_none());
        assert!(!observed.idle_ended.load(Ordering::SeqCst));
        // The task ends: now the closer ends the child as before.
        observed.background_tasks.store(0, Ordering::SeqCst);
        let status = child.wait().unwrap();
        done.store(true, Ordering::SeqCst);
        closer.join().unwrap();
        assert!(!status.success());
        assert!(observed.idle_ended.load(Ordering::SeqCst));
    }
}
