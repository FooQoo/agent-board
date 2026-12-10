use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::acp::AcpDriver;
use super::driver::Attach;
use super::live::LiveHub;
use super::output::{Observed, error_path, follow_with, output_path, session_id_in};
use super::runner::{
    AdapterError, LaunchHandle, LaunchRequest, ProbeState, ProviderAdapter, Spawned,
};
use super::{CardNotes, Claim, ProcessIdentity};
use crate::business::store::session_secret::SECRET_ENV;
use crate::foundation::process::{STOP_GRACE, fingerprint_of, is_alive_as, stop_group};
use crate::system::resources::RunConnections;
use crate::system::store::RuntimeStore;

mod command;
mod denial;
mod end;
mod orphan;
mod resume;
mod signals;

pub(super) use crate::system::scheduler::now_secs;
use command::Launch;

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
    /// The driver the child was launched with.
    driver: &'static AcpDriver,
    /// What the run could have left behind, as it was when it started.
    progress: denial::Progress,
}

/// Real subprocess adapter that spawns `codex` or `claude` per Agent Board attempt. The child writes
/// its output to a log file of its own under `log_dir`, not to a pipe, so it can outlive the
/// server; after a restart the adapter finds it again from the pid and fingerprint the
/// scheduler recorded.
pub struct CliProviderAdapter {
    live: Mutex<HashMap<i64, LiveAttempt>>,
    log_dir: PathBuf,
    stop_grace: Duration,
    /// Where the end of a run started from a board task is recorded, when set.
    store: Option<RuntimeStore>,
    /// Allocates and releases the connection of a session started from the board, when set.
    connections: Option<RunConnections>,
    /// Writes notes on the card a session was started from, when set.
    sessions: Option<CardNotes>,
    /// The attempts whose orphan could not be stopped and was reported once.
    unstoppable: Mutex<std::collections::HashSet<i64>>,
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
            connections: None,
            sessions: None,
            unstoppable: Mutex::default(),
            hub: None,
            data_dir: None,
        }
    }

    /// An adapter that records how each run ended in `store` and gives each session started
    /// from a board task the connection of its agent in the files under `shared`.
    pub fn with_board(store: RuntimeStore, shared: &Path, log_dir: &Path) -> Self {
        Self {
            connections: Some(RunConnections::new(shared, store.clone())),
            sessions: Some(CardNotes::new(shared, store.clone())),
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
}

impl ProviderAdapter for CliProviderAdapter {
    fn start_session(
        &self,
        request: &LaunchRequest,
        spawned: Spawned<'_>,
    ) -> Result<LaunchHandle, AdapterError> {
        // A start that fails at any step returns an error, and the runner releases the
        // connection allocated for it (see `ProviderAdapter::release_connection`).
        if let Some(reason) = super::acp::external_refusal(request) {
            return Err(AdapterError::Failed(reason));
        }
        let Launch {
            command: cmd,
            live,
            env,
            driver,
            prompt: first_message,
            permissions,
        } = self.launch(request);
        let base = first_message.unwrap_or_else(|| command::base_prompt(request));
        let (prompt, new_session_prompt) = self.first_prompts(&request.claim, base);
        let attempt = request.claim.attempt_id.0;
        std::fs::create_dir_all(&self.log_dir).map_err(|e| AdapterError::Failed(e.to_string()))?;
        let out_path = output_path(&self.log_dir, attempt);
        File::create(&out_path).map_err(|e| AdapterError::Failed(e.to_string()))?;
        let err = File::create(error_path(&self.log_dir, attempt))
            .map_err(|e| AdapterError::Failed(e.to_string()))?;
        // Before the child starts, so nothing it does is counted as already there.
        let progress = self.progress(&request.claim);
        let mut command = Command::new(&cmd.program);
        command
            .args(&cmd.args)
            .current_dir(&request.claim.workspace)
            // The ACP client owns the child's stdio and writes the attempt's log itself.
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(err));
        command.envs(env);
        // The secret travels in the environment only: not in the arguments, a file, or a log.
        match &request.connection_secret {
            Some(secret) => command.env(SECRET_ENV, secret),
            None => command.env_remove(SECRET_ENV),
        };
        // The child leads its own process group (and on Windows its own job), so stopping it later
        // reaches the tools it started too, and a signal sent to the server does not reach it.
        let mut child = crate::foundation::process::spawn_group(&mut command)
            .map_err(|e| AdapterError::Failed(e.to_string()))?;

        let pid = child.id();
        eprintln!(
            "agboard: agboard started work={} attempt={} provider={:?} phase={:?} pid={}",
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
        // Recorded before the handshake, which can take seconds, so a restart finds and stops
        // this child (see `runner::Spawned`). A child that cannot be recorded is stopped now.
        if let Err(error) = spawned(&process) {
            stop_group(pid, &process.fingerprint, self.stop_grace);
            let _ = child.wait();
            return Err(error);
        }
        let observed = Observed::default();
        observed.set_native_id(request.claim.native_id.clone());
        let done = Arc::new(AtomicBool::new(false));
        let reader = Some(follow_with(
            out_path.clone(),
            driver,
            observed.clone(),
            done.clone(),
        ));

        // A one-shot session registers in a hub of its own, not the server's: a note is not
        // delivered into it, as it is not into any such run.
        let private_hub = LiveHub::default();
        let hub = match &self.hub {
            Some(hub) if live => hub,
            _ => &private_hub,
        };
        let closer = driver.attach(Attach {
            child: &mut child,
            request,
            prompt: &prompt,
            new_session_prompt: new_session_prompt.as_deref(),
            hub,
            observed: observed.clone(),
            done: done.clone(),
            log: &out_path,
            board: self.board_turn(&request.claim),
            lang: self.log_lang(),
            permissions: &permissions,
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
                progress,
            },
        );
        Ok(LaunchHandle {
            process,
            native_id: request.claim.native_id.clone(),
        })
    }

    fn allocate_connection(&self, claim: &Claim) -> Result<Option<String>, AdapterError> {
        match &self.connections {
            Some(connections) => connections.allocate(claim),
            None => Ok(None),
        }
    }

    fn release_connection(&self, claim: &Claim) {
        if let Some(connections) = &self.connections {
            connections.release(claim);
        }
    }

    fn discard_stale_log(&self, claim: &Claim) {
        let attempt = claim.attempt_id.0;
        for path in [
            output_path(&self.log_dir, attempt),
            error_path(&self.log_dir, attempt),
            crate::system::run_log::notes_path(&self.log_dir, attempt),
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

    fn probe_session(&self, claim: &Claim, process: Option<&ProcessIdentity>) -> ProbeState {
        let mut live = self.live.lock().unwrap_or_else(|e| e.into_inner());
        let Some(entry) = live.get_mut(&claim.attempt_id.0) else {
            drop(live);
            return self.recover_orphan(claim, process);
        };
        match entry.child.try_wait() {
            Ok(None) => {
                self.record_usage(claim, &entry.observed);
                ProbeState::Running {
                    process: entry.process.clone(),
                    native_id: entry.observed.native_id(),
                }
            }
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
                let clean = entry
                    .driver
                    .exited_clean(true, status.success(), &entry.observed);
                if clean {
                    self.check_denial_stop(claim, &entry.progress, &entry.observed);
                }
                let exit_code = entry.observed.recorded_exit(status.code());
                let native_id = self.id_after_end(claim, clean, &entry.observed, native_id);
                self.record_usage(claim, &entry.observed);
                live.remove(&claim.attempt_id.0);
                self.record_end(claim, exit_code, &denied);
                eprintln!(
                    "agboard: agboard exited work={} attempt={} status={} rate_limited={}",
                    claim.work_id.0,
                    claim.attempt_id.0,
                    status,
                    rate_limit.is_some()
                );
                let (outcome, plan_bytes) =
                    self.stopped_outcome(claim, clean, rate_limit, auth_required, output);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::run_log::notes_path;
    use crate::system::scheduler::Provider;
    use crate::system::store::{AttemptId, SessionId, SessionPhase, WorkId};

    #[test]
    fn a_new_attempt_drops_the_log_an_earlier_attempt_with_its_id_left() {
        let dir = tempfile::tempdir().unwrap();
        let adapter = CliProviderAdapter::with_log_dir(dir.path());
        let claim = Claim {
            work_id: WorkId(1),
            session_id: SessionId(1),
            attempt_id: AttemptId(204),
            epoch: 3,
            phase: SessionPhase::Execution,
            provider: Provider::ClaudeCode,
            workspace: dir.path().to_path_buf(),
            contract_id: None,
            native_id: None,
        };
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

        adapter.discard_stale_log(&claim);
        assert!(stale.iter().all(|path| !path.exists()));
        assert!(other.exists(), "another attempt's log stays");
        // Nothing to drop is not an error.
        adapter.discard_stale_log(&claim);
    }
}
