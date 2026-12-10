//! What the server learns from a provider's output. The child writes its output to a log file
//! of its own instead of a pipe, so it can outlive the server; the server follows that file
//! while the child runs and reads it again after a restart.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use super::Provider;
use super::acp::AcpDriver;
use super::driver::select;
use super::usage::UsageTally;
use crate::system::runs::usage::RunUsage;

/// How many output lines are kept for the plan text of a planning session.
const KEPT_LINES: usize = 200;

/// The log file that holds the output (stdout) of one attempt.
pub fn output_path(log_dir: &Path, attempt_id: i64) -> PathBuf {
    log_dir.join(format!("attempt-{attempt_id}.jsonl"))
}

/// The log file that holds the error output (stderr) of one attempt.
pub fn error_path(log_dir: &Path, attempt_id: i64) -> PathBuf {
    log_dir.join(format!("attempt-{attempt_id}.err"))
}

/// Removes the output, error, and notes files of `attempt_id`, which an earlier attempt with the
/// same id may have left (see `ProviderAdapter::discard_stale_log`). A file that is not there is
/// fine; one that cannot be removed is reported in the server log.
pub(super) fn discard_logs(log_dir: &Path, attempt_id: i64) {
    for path in [
        output_path(log_dir, attempt_id),
        error_path(log_dir, attempt_id),
        crate::system::run_log::notes_path(log_dir, attempt_id),
    ] {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => eprintln!(
                "agboard: could not remove the stale log {}: {error}",
                path.display()
            ),
        }
    }
}

/// What has been read from a run's output so far.
#[derive(Clone, Default)]
pub struct Observed {
    pub native_id: Arc<Mutex<Option<String>>>,
    pub rate_limit_until: Arc<Mutex<Option<i64>>>,
    pub lines: Arc<Mutex<Vec<String>>>,
    /// The turns of a session: whether one runs, how many have ended, and when the last turn
    /// event was seen.
    pub turn_active: Arc<AtomicBool>,
    pub turns_ended: Arc<AtomicUsize>,
    pub last_turn_event_ms: Arc<AtomicI64>,
    /// How many background tasks (a CI watcher, a dev server) the live session runs now.
    pub background_tasks: Arc<AtomicUsize>,
    /// The board ended the child because it outlived its last turn: that end is a finished run.
    pub idle_ended: Arc<AtomicBool>,
    /// The provider reported a session id during this attempt. A resumed attempt starts with
    /// the saved id already set, so only this tells that the provider opened the session.
    pub id_reported: Arc<AtomicBool>,
    /// The ACP client ended the session on an error of its own, such as a failed `session/new`.
    pub client_failed: Arc<AtomicBool>,
    /// The provider asked for authentication first (`-32000`): retrying cannot help.
    pub auth_required: Arc<AtomicBool>,
    /// What the agent said, joined: the plan of an ACP planning session.
    pub agent_text: Arc<Mutex<String>>,
    /// The requests the ACP client denied, in order, with why.
    pub denials: Arc<Mutex<Vec<DeniedCall>>>,
    /// The run ended after a denial without leaving a commit or a progress record: it stopped
    /// on the denial, and is not a finished run.
    pub stopped_on_denial: Arc<AtomicBool>,
    /// The tokens and cost the provider reported for this attempt.
    pub usage: Arc<Mutex<UsageTally>>,
}

/// One request the ACP client denied: the tool it is recorded under (`Bash` for a shell
/// command of any agent), what was asked (a command, or a tool call's title), and why, in
/// English and in Japanese. It is the one record of a denial: the run's denied tools are read
/// from these (see [`Observed::denied`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeniedCall {
    pub tool: String,
    pub subject: String,
    pub english: &'static str,
    pub japanese: &'static str,
}

/// The longest request a message quotes; a longer one is cut.
const QUOTED_CHARS: usize = 200;

impl DeniedCall {
    /// The subject as a message quotes it: cut to `QUOTED_CHARS` characters.
    pub fn quoted(&self) -> String {
        quoted(&self.subject)
    }
}

/// `subject`, cut to `QUOTED_CHARS` characters.
pub fn quoted(subject: &str) -> String {
    let mut chars = subject.chars();
    let head: String = chars.by_ref().take(QUOTED_CHARS).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

impl Observed {
    /// The exit code to record: a run the board ended after its last turn finished cleanly.
    pub fn recorded_exit(&self, code: Option<i32>) -> Option<i32> {
        if self.stopped_on_denial.load(Ordering::SeqCst) {
            // The adapter left cleanly, but the run did not do its work.
            Some(code.filter(|c| *c != 0).unwrap_or(1))
        } else if self.idle_ended.load(Ordering::SeqCst) {
            Some(0)
        } else if self.client_failed.load(Ordering::SeqCst) {
            // The adapter may leave cleanly once its input is closed; the run still failed.
            Some(code.filter(|c| *c != 0).unwrap_or(1))
        } else {
            code
        }
    }

    pub fn set_native_id(&self, id: Option<String>) {
        *lock(&self.native_id) = id;
    }

    /// The id the provider itself reported for the session it opened.
    pub fn report_native_id(&self, id: String) {
        *lock(&self.native_id) = Some(id);
        self.id_reported.store(true, Ordering::SeqCst);
    }

    /// Whether the provider reported a session id during this attempt.
    pub fn native_id_reported(&self) -> bool {
        self.id_reported.load(Ordering::SeqCst)
    }

    pub fn native_id(&self) -> Option<String> {
        lock(&self.native_id).clone()
    }

    pub fn rate_limit(&self) -> Option<i64> {
        *lock(&self.rate_limit_until)
    }

    /// The kept output lines, joined: the text of a planning session's plan.
    pub fn output(&self) -> String {
        lock(&self.lines).join("\n")
    }

    /// The plan of a planning session: what an ACP agent said, else the kept output lines.
    pub fn plan_text(&self) -> String {
        let said = lock(&self.agent_text).clone();
        if said.trim().is_empty() {
            self.output()
        } else {
            said
        }
    }

    /// The tools the ACP client denied, each once, in the order they were first denied.
    pub fn denied(&self) -> Vec<String> {
        let mut tools: Vec<String> = Vec::new();
        for call in lock(&self.denials).iter() {
            if !tools.contains(&call.tool) {
                tools.push(call.tool.clone());
            }
        }
        tools
    }

    /// The usage reported so far, when it changed since it was last taken.
    pub fn changed_usage(&self) -> Option<RunUsage> {
        lock(&self.usage).take_changed()
    }

    pub fn denials(&self) -> Vec<DeniedCall> {
        lock(&self.denials).clone()
    }

    /// A turn has ended and none runs now.
    pub fn turn_finished(&self) -> bool {
        self.turns_ended.load(Ordering::SeqCst) > 0 && !self.turn_active.load(Ordering::SeqCst)
    }

    pub fn background_tasks(&self) -> usize {
        self.background_tasks.load(Ordering::SeqCst)
    }

    pub fn turns_ended(&self) -> usize {
        self.turns_ended.load(Ordering::SeqCst)
    }

    pub fn last_turn_event_ms(&self) -> i64 {
        self.last_turn_event_ms.load(Ordering::SeqCst)
    }

    /// A turn starts, as the ACP client records it when it sends a prompt.
    #[cfg(test)]
    pub(super) fn start_turn(&self) {
        self.turn_active.store(true, Ordering::SeqCst);
        self.last_turn_event_ms
            .store(super::live::now_millis(), Ordering::SeqCst);
    }

    /// A turn ends, as the ACP client records it when the prompt is answered.
    #[cfg(test)]
    pub(super) fn end_turn(&self) {
        self.turn_active.store(false, Ordering::SeqCst);
        self.turns_ended.fetch_add(1, Ordering::SeqCst);
        self.last_turn_event_ms
            .store(super::live::now_millis(), Ordering::SeqCst);
    }

    fn take_line(&self, driver: &'static AcpDriver, line: String) {
        if let Some(found) = driver.session_id(&line) {
            self.report_native_id(found);
        }
        if let Some(count) = background_tasks_in(&line) {
            self.background_tasks.store(count, Ordering::SeqCst);
        }
        let mut kept = lock(&self.lines);
        if kept.len() < KEPT_LINES {
            kept.push(line);
        }
    }
}

/// How many background tasks the agent says the session runs now: our agents note it in the
/// `_meta` of an empty thought chunk, `{"board": {"backgroundTasks": 2}}`.
pub(super) fn background_tasks_in(line: &str) -> Option<usize> {
    if !line.contains("\"backgroundTasks\"") {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let count = value["params"]["update"]["_meta"]["board"]["backgroundTasks"].as_u64()?;
    usize::try_from(count).ok()
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Follows the log file of a running child line by line. Once `done` is set, which the
/// caller does after the child has exited, the thread reads to the end of the file and
/// stops, so a joined thread has seen every line.
#[cfg(test)]
pub fn follow(
    path: PathBuf,
    provider: Provider,
    observed: Observed,
    done: Arc<AtomicBool>,
) -> JoinHandle<()> {
    follow_with(path, select(provider), observed, done)
}

/// `follow`, reading the lines as `driver` does.
pub(super) fn follow_with(
    path: PathBuf,
    driver: &'static AcpDriver,
    observed: Observed,
    done: Arc<AtomicBool>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let Ok(file) = File::open(&path) else {
            return;
        };
        let mut reader = BufReader::new(file);
        let mut pending = String::new();
        loop {
            let finished = done.load(Ordering::SeqCst);
            let read = reader.read_line(&mut pending).unwrap_or(0);
            if read > 0 {
                if pending.ends_with('\n') {
                    let line = std::mem::take(&mut pending);
                    observed.take_line(driver, line.trim_end().to_owned());
                }
                continue;
            }
            if finished {
                if !pending.is_empty() {
                    observed.take_line(driver, std::mem::take(&mut pending));
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    })
}

/// The latest session id a run's log file reports; `None` when the file is missing or has
/// none. Used after a restart, when no thread followed the child.
pub fn session_id_in(path: &Path, provider: Provider) -> Option<String> {
    let file = File::open(path).ok()?;
    let lines = BufReader::new(file).lines().map_while(Result::ok);
    let driver = select(provider);
    lines.filter_map(|line| driver.session_id(&line)).last()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_session_id_in_a_log_wins() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("log.jsonl");
        std::fs::write(
            &path,
            "{\"id\":\"a\",\"result\":{\"sessionId\":\"old\"}}\nnot json\n{\"id\":\"b\",\"result\":{\"sessionId\":\"new\"}}\n",
        )
        .unwrap();
        assert_eq!(
            session_id_in(&path, Provider::Codex).as_deref(),
            Some("new")
        );
        assert_eq!(
            session_id_in(&dir.path().join("none"), Provider::Codex),
            None
        );
    }

    #[test]
    fn a_new_attempt_drops_the_log_an_earlier_attempt_with_its_id_left() {
        use crate::system::run_log::notes_path;
        let dir = tempfile::tempdir().unwrap();
        // An old planning session wrote these under the same id.
        let stale = [
            output_path(dir.path(), 204),
            error_path(dir.path(), 204),
            notes_path(dir.path(), 204),
        ];
        for path in &stale {
            std::fs::write(
                path,
                "{\"board\":\"notice\",\"text\":\"a planning session\"}\n",
            )
            .unwrap();
        }
        let other = output_path(dir.path(), 205);
        std::fs::write(&other, "kept\n").unwrap();

        discard_logs(dir.path(), 204);
        assert!(stale.iter().all(|path| !path.exists()));
        assert!(other.exists(), "another attempt's log stays");
        // Nothing to drop is not an error.
        discard_logs(dir.path(), 204);
    }

    #[test]
    fn the_agent_reports_background_tasks_in_a_thought_chunk() {
        let line = r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":""},"_meta":{"board":{"backgroundTasks":2}}}}}"#;
        assert_eq!(background_tasks_in(line), Some(2));
        assert_eq!(background_tasks_in(r#"{"method":"session/update"}"#), None);
        assert_eq!(background_tasks_in("not json backgroundTasks"), None);
    }

    #[test]
    fn following_a_file_sees_every_line_once_done_is_set() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("log.jsonl");
        std::fs::write(&path, "").unwrap();
        let observed = Observed::default();
        let done = Arc::new(AtomicBool::new(false));
        let handle = follow(
            path.clone(),
            Provider::Codex,
            observed.clone(),
            done.clone(),
        );
        std::fs::write(
            &path,
            "{\"id\":\"a\",\"result\":{\"sessionId\":\"t1\"}}\nlast",
        )
        .unwrap();
        done.store(true, Ordering::SeqCst);
        handle.join().unwrap();
        assert_eq!(lock(&observed.native_id).as_deref(), Some("t1"));
        assert_eq!(lock(&observed.lines).len(), 2);
    }
}
