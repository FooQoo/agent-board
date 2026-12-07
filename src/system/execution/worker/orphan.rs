//! Finding a child again after the server restarted.

use super::{CliProviderAdapter, is_alive_as, now_secs, output_path, session_id_in, stop_group};
use crate::system::scheduler::runner::ProviderAdapter;
use crate::system::scheduler::{Claim, ProbeState, ProcessIdentity, StoppedOutcome};

impl CliProviderAdapter {
    /// The attempt has no child of this server: the server restarted since it was started. If
    /// the recorded process is still the same process, it is an orphan and is stopped; a pid
    /// that no longer matches its fingerprint is a different process and is never touched.
    /// Either way the attempt is retried, and the retry resumes the session whose id the
    /// log file holds.
    ///
    /// The process is recorded as soon as the child exists, before the handshake (see
    /// `runner::Spawned`), so a started attempt without one never got as far as a child.
    ///
    /// An orphan that cannot be stopped keeps its slot (it still holds the workspace) and is
    /// tried again on each pass, but loses its connection at once: the board no longer follows
    /// it, so it must not change cards. It is reported once per attempt, not on every pass.
    pub(super) fn recover_orphan(
        &self,
        claim: &Claim,
        process: Option<&ProcessIdentity>,
    ) -> ProbeState {
        if let Some(process) = process
            && is_alive_as(process.pid, &process.fingerprint)
        {
            let first = self
                .unstoppable
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(claim.attempt_id.0);
            if first {
                eprintln!(
                    "agboard: agboard stopping orphan work={} attempt={} pid={}",
                    claim.work_id.0, claim.attempt_id.0, process.pid
                );
            }
            if !stop_group(process.pid, &process.fingerprint, self.stop_grace) {
                if first {
                    eprintln!(
                        "agboard: agboard could not stop orphan work={} attempt={} pid={}; it is tried again on each pass",
                        claim.work_id.0, claim.attempt_id.0, process.pid
                    );
                }
                self.release_connection(claim);
                return ProbeState::Unknown;
            }
        }
        self.unstoppable
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&claim.attempt_id.0);
        let log = output_path(&self.log_dir, claim.attempt_id.0);
        let native_id = session_id_in(&log, claim.provider).or_else(|| claim.native_id.clone());
        self.record_end(claim, None, &[]);
        let outcome = if self.stop_requested(claim) {
            StoppedOutcome::Canceled
        } else {
            StoppedOutcome::Retry { now: now_secs() }
        };
        ProbeState::Stopped {
            outcome,
            plan_bytes: None,
            native_id,
        }
    }
}
