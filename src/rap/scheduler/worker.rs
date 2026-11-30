use std::collections::HashMap;
use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::driver::{Attach, LiveDriver};
use super::live::LiveHub;
use super::output::{Observed, error_path, follow_with, output_path, session_id_in};
use super::process::{STOP_GRACE, fingerprint_of, is_alive_as, stop_group};
use super::runner::{AdapterError, LaunchHandle, LaunchRequest, ProbeState, ProviderAdapter};
use super::{BoardSessions, Claim, ProcessIdentity, StoppedOutcome};
use crate::agent::connection_store::SECRET_ENV;
use crate::rap::{RapStore, SessionPhase};

mod command;
mod orphan;
mod resume;
mod signals;

use command::{Launch, note_fallback};
pub(super) use signals::now_secs;

struct LiveAttempt {
    child: Child,
    process: ProcessIdentity,
    observed: Observed,
    /// Set when the child has exited, so the reader thread knows to stop at the end of the file.
    done: Arc<AtomicBool>,
    /// The thread that follows the child's log file; joined when the child has exited so that
    /// every line, including the one that carries the session id, has been seen.
    reader: Option<std::thread::JoinHandle<()>>,
    /// The thread that closes the stdin of a live session once its turns are over.
    closer: Option<std::thread::JoinHandle<()>>,
    /// The driver the child was launched with, and whether it runs live.
    driver: &'static dyn LiveDriver,
    live: bool,
}

/// Real subprocess adapter that spawns `codex` or `claude` per RAP attempt. The child writes
/// its output to a log file of its own under `log_dir`, not to a pipe, so it can outlive the
/// server; after a restart the adapter finds it again from the pid and fingerprint the
/// scheduler recorded.
pub struct CliProviderAdapter {
    live: Mutex<HashMap<i64, LiveAttempt>>,
    log_dir: PathBuf,
    stop_grace: Duration,
    /// Where the end of a run started from a board task is recorded, when set.
    store: Option<RapStore>,
    /// Opens and revokes the connection of a session started from a board task, when set.
    sessions: Option<BoardSessions>,
    /// Where live sessions are registered; without it every child runs one-shot.
    hub: Option<LiveHub>,
    /// The board's data area, which the planning run of a request needs to write, when set.
    data_dir: Option<PathBuf>,
}

impl CliProviderAdapter {
    /// An adapter whose children write their logs under `log_dir`.
    pub fn with_log_dir(log_dir: &Path) -> Self {
        Self {
            live: Mutex::new(HashMap::new()),
            log_dir: log_dir.to_path_buf(),
            stop_grace: STOP_GRACE,
            store: None,
            sessions: None,
            hub: None,
            data_dir: None,
        }
    }

    /// An adapter that records how each run ended in `store` and gives each session started
    /// from a board task the connection of its agent in the files under `shared`.
    pub fn with_board(store: RapStore, shared: &Path, log_dir: &Path) -> Self {
        Self {
            sessions: Some(BoardSessions::new(shared, store.clone())),
            store: Some(store),
            data_dir: Some(shared.to_path_buf()),
            ..Self::with_log_dir(log_dir)
        }
    }

    /// Run execution sessions live, registered in `hub`.
    #[must_use]
    pub fn with_live(mut self, hub: LiveHub) -> Self {
        self.hub = Some(hub);
        self
    }

    /// How long an orphan gets to leave after an interrupt before it is killed.
    #[must_use]
    pub fn with_stop_grace(mut self, grace: Duration) -> Self {
        self.stop_grace = grace;
        self
    }

    fn close_connection(&self, claim: &Claim) {
        if let Some(sessions) = &self.sessions {
            sessions.close(claim);
        }
    }

    fn record_end(&self, claim: &Claim, exit_code: Option<i32>, denied: &[String]) {
        self.close_connection(claim);
        if let Some(store) = &self.store {
            let _ = store.record_board_run_end(claim.work_id, now_secs(), exit_code, denied);
        }
    }
}

impl ProviderAdapter for CliProviderAdapter {
    fn start_session(&self, request: &LaunchRequest) -> Result<LaunchHandle, AdapterError> {
        if let Some(reason) = super::acp::external_refusal(request) {
            self.close_connection(&request.claim);
            return Err(AdapterError::Failed(reason));
        }
        let prompt = match request.claim.phase {
            SessionPhase::Planning => {
                "Create a concise implementation plan for this task. Do not modify files."
                    .to_owned()
            }
            SessionPhase::Execution => request
                .contract_document
                .as_deref()
                .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
                .unwrap_or_else(|| "Execute the approved task.".to_owned()),
        };
        let attempt = request.claim.attempt_id.0;
        std::fs::create_dir_all(&self.log_dir).map_err(|e| AdapterError::Failed(e.to_string()))?;
        let out_path = output_path(&self.log_dir, attempt);
        let mut out = File::create(&out_path).map_err(|e| AdapterError::Failed(e.to_string()))?;
        let err = File::create(error_path(&self.log_dir, attempt))
            .map_err(|e| AdapterError::Failed(e.to_string()))?;
        let Launch {
            command: cmd,
            live,
            env,
            driver,
            fallback,
            prompt: first_message,
        } = self.launch(request, &prompt);
        let prompt = first_message.unwrap_or(prompt);
        note_fallback(&mut out, fallback.as_deref());
        let mut command = Command::new(&cmd.program);
        command
            .args(&cmd.args)
            .current_dir(&request.claim.workspace)
            .stdin(if live { Stdio::piped() } else { Stdio::null() })
            .stdout(if driver.owns_stdout() {
                Stdio::piped()
            } else {
                Stdio::from(out)
            })
            .stderr(Stdio::from(err))
            // The child leads its own process group, so stopping it later reaches the tools it
            // started too, and a signal sent to the server does not reach it.
            .process_group(0);
        command.envs(env);
        // The secret travels in the environment only: not in the arguments, a file, or a log.
        match &request.connection_secret {
            Some(secret) => command.env(SECRET_ENV, secret),
            None => command.env_remove(SECRET_ENV),
        };
        let mut child = command.spawn().map_err(|e| {
            self.close_connection(&request.claim);
            AdapterError::Failed(e.to_string())
        })?;

        let pid = child.id();
        eprintln!(
            "rap: rap started work={} attempt={} provider={:?} phase={:?} pid={}",
            request.claim.work_id.0,
            request.claim.attempt_id.0,
            request.claim.provider,
            request.claim.phase,
            pid
        );
        let process = ProcessIdentity {
            pid,
            fingerprint: fingerprint_of(pid),
        };
        let observed = Observed::default();
        observed.set_native_id(request.claim.native_id.clone());
        let done = Arc::new(AtomicBool::new(false));
        let reader = Some(follow_with(
            out_path.clone(),
            driver,
            observed.clone(),
            done.clone(),
        ));

        let closer = self.hub.as_ref().filter(|_| live).and_then(|hub| {
            driver.attach(Attach {
                child: &mut child,
                request,
                prompt: &prompt,
                hub,
                observed: observed.clone(),
                done: done.clone(),
                log: &out_path,
                board: self.board_turn(&request.claim),
            })
        });
        self.live.lock().unwrap_or_else(|e| e.into_inner()).insert(
            attempt,
            LiveAttempt {
                child,
                process: process.clone(),
                observed,
                done,
                reader,
                closer,
                driver,
                live,
            },
        );
        Ok(LaunchHandle {
            process,
            native_id: request.claim.native_id.clone(),
        })
    }

    fn open_connection(&self, claim: &Claim) -> Result<Option<String>, AdapterError> {
        match &self.sessions {
            Some(sessions) => sessions.open(claim),
            None => Ok(None),
        }
    }

    fn probe_session(&self, claim: &Claim, process: Option<&ProcessIdentity>) -> ProbeState {
        let mut live = self.live.lock().unwrap_or_else(|e| e.into_inner());
        let Some(entry) = live.get_mut(&claim.attempt_id.0) else {
            drop(live);
            return self.recover_orphan(claim, process);
        };
        match entry.child.try_wait() {
            Ok(None) => ProbeState::Running {
                process: entry.process.clone(),
                native_id: entry.observed.native_id(),
            },
            Ok(Some(status)) => {
                entry.done.store(true, Ordering::SeqCst);
                if let Some(reader) = entry.reader.take() {
                    let _ = reader.join();
                }
                if let Some(closer) = entry.closer.take() {
                    let _ = closer.join();
                }
                if let Some(hub) = &self.hub {
                    hub.remove(claim.work_id.0);
                }
                let native_id = entry.observed.native_id();
                let rate_limit = entry.observed.rate_limit();
                let output = entry.observed.plan_text();
                let auth_required = entry.observed.auth_required.load(Ordering::SeqCst);
                let denied = entry.observed.denied();
                let exit_code = entry.observed.recorded_exit(status.code());
                let clean =
                    entry
                        .driver
                        .exited_clean(entry.live, status.success(), &entry.observed);
                let native_id = self.id_after_end(claim, clean, &entry.observed, native_id);
                live.remove(&claim.attempt_id.0);
                self.record_end(claim, exit_code, &denied);
                eprintln!(
                    "rap: rap exited work={} attempt={} status={} rate_limited={}",
                    claim.work_id.0,
                    claim.attempt_id.0,
                    status,
                    rate_limit.is_some()
                );
                let (outcome, plan_bytes) = if self.stop_requested(claim) {
                    (StoppedOutcome::Canceled, None)
                } else if let Some(until) = rate_limit {
                    (StoppedOutcome::RateLimited { until }, None)
                } else if !clean && auth_required {
                    (StoppedOutcome::AuthRequired, None)
                } else if !clean {
                    (StoppedOutcome::Retry { now: now_secs() }, None)
                } else if self.request_plan_brief(claim).is_some() {
                    (StoppedOutcome::Planned, None)
                } else if claim.phase == SessionPhase::Planning {
                    (StoppedOutcome::PlanReady, Some(output.into_bytes()))
                } else {
                    (StoppedOutcome::Verify, None)
                };
                ProbeState::Stopped {
                    outcome,
                    plan_bytes,
                    native_id,
                }
            }
            Err(_) => ProbeState::Unknown,
        }
    }
}
