//! How a run ends: the one place where a run gives back what it holds when its card is done,
//! archived, or deleted, when a person stops it, or when another run of its owner takes its
//! place.
//!
//! [`RuntimeHost::end_run`] is the only way a run is ended from outside the worker. It goes in
//! two steps, and a caller calls it again until it answers [`Ended::Released`]:
//!
//! 1. While a dispatch of the run holds a session slot, the stop is recorded first (so the
//!    worker reads the end of the process as a stop and never retries it), and the process is
//!    stopped. The slot stays: the worker releases it when it sees the process leave, together
//!    with the connection of the attempt and the child it collects. Releasing the slot first
//!    would hide that end from the worker.
//! 2. Once no dispatch holds a slot, the connections opened for its attempts are revoked and
//!    its card lets go of the one it ran on, and a deleted owner's recovery ledger is
//!    forgotten. Then the work item is closed in one transaction (`finish_run`): its
//!    reservation, its wait, and its worktree are released and its end time is set. The work
//!    item is closed last, so a failure before it leaves the run open for the next call.
//!
//! A run that waits to start and gives way to a new run of its card is not ended here:
//! [`RuntimeHost::prepare_replace`] does the first part, and the registration of the new run
//! closes the work item in its own transaction (`finish_run_in`), so a failed registration leaves
//! the waiting run as it was.
//!
//! Whether a card is done, archived, or deleted is judged in [`fate`] alone.

pub mod fate;
mod finish;
mod purge;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

pub use fate::{card_fate, fate_of_read, run_end_of};
pub(crate) use finish::{EndTime, stamp_end};
pub use purge::RunOwnerRows;

use crate::business::store::FileStore;
use crate::foundation::process::STOP_GRACE;
use crate::system::execution::stop_run;
use crate::system::{
    runs::RunOwner, runs::is_run_key, store::RuntimeError, store::RuntimeHost, store::WorkId,
};

/// Why a run ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunEnd {
    /// Its card is done or archived, or the epic of its run is done.
    Finished,
    /// Its card, or the epic of its run, was deleted.
    Deleted,
    /// A person stopped it, or the board did on a person's behalf. The stop is recorded, so
    /// nothing retries or resumes the run by itself.
    Stopped,
    /// It waits to start, or to be retried, and another run of its owner takes its place. A
    /// run whose process is going is left alone.
    Replaced,
}

/// Where an end stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// The run holds nothing any more.
    Released,
    /// The process was stopped, and the worker has still to see it leave; call again.
    Stopping,
    /// The run holds a slot without a process yet: it is starting. For a replaced run, also a
    /// run whose process is going. Nothing changed; call again later.
    Starting,
    /// The process did not leave after it was interrupted and then killed.
    Alive,
}

impl RuntimeHost {
    /// End the run of `work` as `end`, as far as it can go now (see the module).
    pub fn end_run(
        &self,
        files: &FileStore,
        work: WorkId,
        end: RunEnd,
    ) -> Result<Ended, RuntimeError> {
        self.end_run_step(files, work, end, None::<fn()>)
    }

    /// [`end_run`](Self::end_run), called again until the worker has seen the stopped process
    /// leave, for at most `wait`. `before_signal` runs once, after the stop is recorded and
    /// before the process is signalled, when there is a process to stop: a person's stop puts
    /// the card to Paused there, so the connection the worker revokes finds nothing left to
    /// pause.
    pub fn end_run_and_wait(
        &self,
        files: &FileStore,
        work: WorkId,
        end: RunEnd,
        before_signal: Option<impl FnOnce()>,
        wait: Duration,
    ) -> Result<Ended, RuntimeError> {
        let deadline = Instant::now() + wait;
        let mut before_signal = before_signal;
        loop {
            let ended = self.end_run_step(files, work, end, before_signal.take())?;
            if ended != Ended::Stopping || Instant::now() >= deadline {
                return Ok(ended);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// End, as stopped, the runs whose stop the scheduler's reconcile has just confirmed
    /// (`ReconcileReport::stopped`). The worker calls it right after each reconcile and before it
    /// dispatches anything, so a stop that a restart interrupted, or that a person stopped
    /// waiting for, is finished here like any other: nothing else would end such a run, because
    /// its work item is no longer one the sweep of finished cards looks at.
    pub fn end_stopped_runs(&self, files: &FileStore, stopped: &[WorkId]) {
        for work in stopped {
            if let Err(error) = self.end_run(files, *work, RunEnd::Stopped) {
                eprintln!(
                    "scheduler: ending the stopped work {} failed: {error}",
                    work.0
                );
            }
        }
    }

    fn end_run_step(
        &self,
        files: &FileStore,
        work: WorkId,
        end: RunEnd,
        before_signal: Option<impl FnOnce()>,
    ) -> Result<Ended, RuntimeError> {
        let now = chrono::Utc::now().timestamp();
        if let Some(process) = self.scheduler.held_process(work)? {
            let (true, Some((pid, fingerprint))) = (end != RunEnd::Replaced, process) else {
                return Ok(Ended::Starting);
            };
            self.store.request_board_run_stop(work, now)?;
            if let Some(before_signal) = before_signal {
                before_signal();
            }
            if !stop_run(&self.live, work.0, pid, &fingerprint, STOP_GRACE) {
                return Ok(Ended::Alive);
            }
            self.wake_worker();
            return Ok(Ended::Stopping);
        }
        self.release_outside(files, work, end)?;
        if !self.store.finish_run(work, now, end)? {
            // A dispatch took the run between the two reads.
            return Ok(Ended::Starting);
        }
        // The slot, the workspace, or the worktree is free: a queued run may take it.
        self.wake_worker();
        Ok(Ended::Released)
    }

    /// Get the run of `work`, which waits to start, ready to give way to another run of its card:
    /// what it holds outside the database is given back, and the work item itself is closed by
    /// the registration of the run that takes its place (`CardRunRecord::replaces`), in the same
    /// transaction. Answers `false`, and changes nothing, when the run holds a session slot: it
    /// is starting, and keeps the card.
    pub fn prepare_replace(&self, files: &FileStore, work: WorkId) -> Result<bool, RuntimeError> {
        if self.scheduler.held_process(work)?.is_some() {
            return Ok(false);
        }
        self.release_outside(files, work, RunEnd::Replaced)?;
        Ok(true)
    }

    /// Give back what the run of `work` holds outside the database. It goes before the work item
    /// is closed: a failure here leaves the work item open, so the next call does it again, and
    /// doing it twice changes nothing. Only the attempts that have ended are revoked, so a
    /// dispatch that takes the run meanwhile keeps the connection of its own attempt.
    fn release_outside(
        &self,
        files: &FileStore,
        work: WorkId,
        end: RunEnd,
    ) -> Result<(), RuntimeError> {
        if let Some((project, task)) = self.store.board_run_of(work)? {
            let owner = if is_run_key(task) {
                RunOwner::Epic(task)
            } else {
                RunOwner::Card(task)
            };
            if let Ok(id) = project.parse() {
                let attempts = self.store.attempts_of(work)?;
                let card = (!is_run_key(task)).then_some(task);
                files
                    .end_run_connections(
                        &id,
                        &attempts,
                        card,
                        end == RunEnd::Finished,
                        crate::clock::now(),
                    )
                    .map_err(|e| RuntimeError::Io(std::io::Error::other(e.to_string())))?;
            }
            if end == RunEnd::Deleted {
                self.store.forget_recovery(&project, &owner)?;
            }
        }
        Ok(())
    }
}
