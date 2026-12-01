//! Automatic recovery of the runs of cards that stopped.
//!
//! The run-state sweep (`run_state_sweep`) derives why each card stopped (`RunReason`). A stop
//! that a second try can undo is retried here, within bounds (see `policy`):
//!
//! - `failed`, `stalled`, `denied`, and `ended_unmet`: the same agent resumes the saved session,
//!   with a note that says why the run stopped (see `resume_note`). A stalled run is stopped
//!   first.
//! - `rate_limited` and `auth_required`: the card is handed to another live agent that has the
//!   execution role and a tool and whose provider is not at its own limit, in ID order, in the
//!   same worktree and branch and with the run logs in its first message. With no such agent a
//!   usage limit is waited out. No other stop ever changes the agent.
//!
//! Each automatic recovery is one line in the card's history and never a notification. What the
//! recovery has done is counted in `board_recovery`; the count is forgotten when the card makes
//! progress and when it is older than the recovery window. A card of an epic is left to the
//! epic's own run.

pub(super) mod answers;
mod ask;
mod policy;
mod stalled;
mod target;

use crate::domain::{ProjectId, RunReason, RunStateInfo};
use crate::file_store::FileStore;
use crate::file_store::model::TaskView;
use crate::rap::scheduler::Provider;
use crate::rap::{RecoveryRow, RunOwner};
use crate::server::AppState;
use crate::server::api::board_run_start::{
    Order, StartOptions, resolve_card_agent, start_card_run_with,
};
use crate::server::api::rap_bridge::provider_for_tool;
use crate::server::api::resume_note::Recovery;
use policy::{Retry, Switch};

/// A card that stopped, as the run-state sweep saw it.
pub(super) struct Stopped {
    pub project: ProjectId,
    pub task: TaskView,
    pub info: RunStateInfo,
}

/// Whether the recovery looks at a card in this state at all.
pub(super) fn wants(task: &TaskView, info: &RunStateInfo) -> bool {
    task.epic_id.is_none()
        && !task.awaiting_answer
        && matches!(
            info.reason,
            Some(
                RunReason::Failed
                    | RunReason::Stalled
                    | RunReason::Denied
                    | RunReason::EndedUnmet
                    | RunReason::RateLimited
                    | RunReason::AuthRequired
            )
        )
}

/// Recovers what can be recovered, once. It runs on the sweep's blocking thread.
pub(super) fn recover(state: &AppState, stopped: &[Stopped]) {
    let now = chrono::Utc::now().timestamp();
    let _ = state.rap.store.expire_recovery(now - policy::WINDOW_SECS);
    for card in stopped {
        let Some(reason) = card.info.reason else {
            continue;
        };
        let owner = RunOwner::Card(card.task.id);
        let progress = progress_of(&card.task);
        let mut rows = state
            .rap
            .store
            .recovery_rows(card.project.as_str(), &owner)
            .unwrap_or_default();
        if rows.iter().any(|row| progress > row.progress) {
            let _ = state
                .rap
                .store
                .clear_recovery(card.project.as_str(), &owner);
            rows.clear();
        }
        let step = Step {
            state,
            card,
            reason,
            owner,
            rows: &rows,
            progress,
            now,
        };
        match reason {
            RunReason::RateLimited | RunReason::AuthRequired => step.hand_over(),
            _ => step.retry(),
        }
    }
}

/// What a card has achieved: acceptance conditions met plus results delivered.
fn progress_of(task: &TaskView) -> i64 {
    let met = task.acceptance.iter().filter(|item| item.done).count();
    (met + task.results.len()) as i64
}

/// One card's turn in a sweep.
struct Step<'a> {
    state: &'a AppState,
    card: &'a Stopped,
    reason: RunReason,
    owner: RunOwner,
    rows: &'a [RecoveryRow],
    progress: i64,
    now: i64,
}

impl Step<'_> {
    fn row(&self, kind: &str) -> Option<&RecoveryRow> {
        self.rows.iter().find(|row| row.kind == kind)
    }

    /// Starts the card's next run as a recovery; whether it was accepted.
    fn start(&self, agent: Option<&str>, recovery: &Recovery) -> bool {
        let options = StartOptions {
            queue_when_busy: true,
            order: Order::Ignore,
            agent,
            recovery: Some(recovery),
        };
        match start_card_run_with(self.state, &self.card.project, self.card.task.id, &options) {
            Ok(_) => true,
            Err(error) => {
                // The next sweep tries again; the server's log says why it could not start.
                eprintln!(
                    "recovery: the run of card #{} of project {} was not started: {error:?}",
                    self.card.task.id,
                    self.card.project.as_str()
                );
                false
            }
        }
    }

    fn record(&self, kind: &str, left: Option<&str>) {
        let _ = self.state.rap.store.record_recovery(
            self.card.project.as_str(),
            &self.owner,
            kind,
            self.now,
            self.progress,
            left,
        );
    }

    /// The same agent resumes the saved session, a bounded number of times.
    fn retry(&self) {
        let done = self.row(self.reason.as_str()).map_or(0, |row| row.attempts);
        let since = self.card.info.since.map_or(self.now, |at| at.timestamp());
        match policy::retry(self.reason, done, since, self.now, policy::base_delay()) {
            Retry::Go { attempt, limit } => {
                let id = self.card.task.id;
                if self.reason == RunReason::Stalled
                    && !stalled::stop_stalled(self.state, &self.card.project, id)
                {
                    return;
                }
                // The agent of the last run continues it, also after a hand-over left the card
                // with its first agent.
                let agent = self
                    .state
                    .rap
                    .store
                    .latest_run_agent(self.card.project.as_str(), id)
                    .ok()
                    .flatten()
                    .filter(|latest| Some(latest.as_str()) != self.card.task.agent_id.as_deref());
                if self.start(agent.as_deref(), &Recovery::Retry { attempt, limit }) {
                    self.record(self.reason.as_str(), None);
                }
            }
            Retry::Exhausted => {
                let files = FileStore::open(&self.state.shared);
                if let Some((from, _)) = self.last_agent(&files) {
                    self.raise_question(&files, &from);
                }
            }
            Retry::Wait | Retry::Not => {}
        }
    }

    /// The agent of the card's last run and the provider of its tool: the agent the card was
    /// taken away from, or the one that gives up.
    fn last_agent(&self, files: &FileStore) -> Option<(String, Provider)> {
        let project = &self.card.project;
        let (own, own_provider) = resolve_card_agent(files, project, &self.card.task).ok()?;
        let from = self
            .state
            .rap
            .store
            .latest_run_agent(project.as_str(), self.card.task.id)
            .ok()
            .flatten()
            .unwrap_or(own);
        let provider = files
            .registered_agent(project, &from)
            .ok()
            .flatten()
            .and_then(|agent| provider_for_tool(files.shared_dir(), agent.tool.as_deref()))
            .unwrap_or(own_provider);
        Some((from, provider))
    }

    /// A usage limit or a missing sign-in: another agent takes the card over.
    fn hand_over(&self) {
        let files = FileStore::open(&self.state.shared);
        let project = &self.card.project;
        let Some((from, from_provider)) = self.last_agent(&files) else {
            return;
        };
        let switched = self.row("switch");
        let left: Vec<String> = switched.map_or_else(Vec::new, |row| row.left_agents.clone());
        let targets = target::targets(
            self.state,
            &files,
            &target::Wanted {
                project,
                from: &from,
                from_provider,
                left: &left,
                now: self.now,
            },
        );
        let done = switched.map_or(0, |row| row.attempts);
        match policy::switch(self.reason, done, &targets) {
            Switch::Go(to) => {
                let name = |id: &str| {
                    files
                        .registered_agent(project, id)
                        .ok()
                        .flatten()
                        .map_or_else(|| id.to_owned(), |agent| agent.name)
                };
                let recovery = Recovery::Switch {
                    from: name(&from),
                    to: name(&to),
                    reason: self.reason,
                };
                if self.start(Some(&to), &recovery) {
                    self.record("switch", Some(&from));
                }
            }
            // A usage limit with nobody to take over is waited out; a missing sign-in is not.
            Switch::NoTarget if self.reason == RunReason::RateLimited => {}
            Switch::NoTarget | Switch::Exhausted => self.raise_question(&files, &from),
            Switch::Not => {}
        }
    }
}
