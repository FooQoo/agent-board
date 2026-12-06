//! One card's turn in a recovery sweep: the retry of a stop, the hand-over to another agent, and
//! the counting of both.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use super::policy::{self, Retry, Switch};
use super::{Stopped, epic, stalled, target};
use crate::business::store::FileStore;
use crate::business::store::model::TaskView;
use crate::domain::RunReason;
use crate::server::AppState;
use crate::server::runs::agent::{provider_for_tool, resolve_card_agent};
use crate::server::runs::resume_note::{Recovery, Stop};
use crate::server::runs::start::{Alone, Order, StartOptions, start_card_run_with};
use crate::system::scheduler::Provider;
use crate::system::{recovery::RecoveryRow, runs::RunOwner};

/// The stalled runs being stopped and resumed off the sweep, by project and card.
static IN_FLIGHT: Mutex<Option<HashSet<(String, i64)>>> = Mutex::new(None);
/// When the log last said that a card's run could not be started, so it says so now and then.
static LOGGED: Mutex<Option<HashMap<(String, i64), i64>>> = Mutex::new(None);
/// How often the same refusal is logged for one card, in seconds.
const LOG_EVERY_SECS: i64 = 600;

/// What a card has achieved: acceptance conditions met plus results delivered.
pub(super) fn progress_of(task: &TaskView) -> i64 {
    let met = task.acceptance.iter().filter(|item| item.done).count();
    (met + task.results.len()) as i64
}

/// One card's turn in a sweep.
pub(super) struct Step<'a> {
    pub(super) state: &'a Arc<AppState>,
    pub(super) card: &'a Stopped,
    pub(super) reason: RunReason,
    pub(super) owner: RunOwner,
    pub(super) rows: &'a [RecoveryRow],
    pub(super) progress: i64,
    pub(super) now: i64,
}

impl Step<'_> {
    pub(super) fn row(&self, kind: &str) -> Option<&RecoveryRow> {
        self.rows.iter().find(|row| row.kind == kind)
    }

    /// Whether the owner has had its share of automatic recoveries in the last 24 hours; the
    /// question is raised once, and nothing more is done until the window moves on.
    pub(super) fn capped(&self) -> bool {
        let count = self
            .state
            .runtime
            .store
            .cap_count(
                self.card.project.as_str(),
                &self.owner,
                self.now,
                policy::CAP_WINDOW_SECS,
            )
            .unwrap_or(0);
        if count < policy::CAP_PER_DAY {
            return false;
        }
        let files = FileStore::open(&self.state.shared);
        if let Some((from, _)) = self.last_agent(&files) {
            self.raise_question(&files, &from);
        }
        true
    }

    /// Starts the next run of the card or the epic as a recovery; whether it was accepted.
    pub(super) fn start(&self, agent: Option<&str>, recovery: &Recovery) -> bool {
        let project = &self.card.project;
        let outcome = match &self.card.epic {
            Some(run) => {
                let stop = Stop {
                    reason: Some(self.reason),
                    detail: self.card.info.detail.as_deref(),
                    unmet: &run.unmet,
                };
                epic::start(self.state, run, project, agent, recovery, &stop)
            }
            None => {
                let options = StartOptions {
                    queue_when_busy: true,
                    order: Order::Ignore,
                    agent,
                    recovery: Some(recovery),
                    alone: Alone::Unchecked,
                };
                start_card_run_with(self.state, project, self.card.task.id, &options)
                    .map(|_| ())
                    .map_err(|error| format!("{error:?}"))
            }
        };
        match outcome {
            Ok(()) => {
                let _ = self.state.runtime.store.record_cap(
                    project.as_str(),
                    &self.owner,
                    self.now,
                    policy::CAP_WINDOW_SECS,
                );
                true
            }
            Err(error) => {
                // The next sweep tries again; the server's log says why it could not start, and
                // says it again only now and then.
                let key = (project.as_str().to_owned(), self.card.key());
                let mut logged = LOGGED.lock().unwrap_or_else(|e| e.into_inner());
                let last = logged.get_or_insert_with(HashMap::new);
                if last
                    .get(&key)
                    .is_none_or(|at| self.now - at >= LOG_EVERY_SECS)
                {
                    last.insert(key, self.now);
                    eprintln!(
                        "recovery: the run of {} of project {} was not started: {error}",
                        self.card.subject(),
                        project.as_str()
                    );
                }
                false
            }
        }
    }

    pub(super) fn record(&self, kind: &str, left: Option<&str>) {
        let _ = self.state.runtime.store.record_recovery(
            self.card.project.as_str(),
            &self.owner,
            kind,
            self.now,
            self.progress,
            left,
        );
    }

    /// The agent of the last run continues it, also after a hand-over left the card with its
    /// first agent.
    pub(super) fn continuing_agent(&self) -> Option<String> {
        self.state
            .runtime
            .store
            .latest_run_agent_of(self.card.project.as_str(), &self.owner)
            .ok()
            .flatten()
            .filter(|latest| Some(latest.as_str()) != self.card.task.agent_id.as_deref())
    }

    /// The same agent resumes the saved session, a bounded number of times.
    pub(super) fn retry(&self) {
        let done = self.row(self.reason.as_str()).map_or(0, |row| row.attempts);
        let since = self.card.info.since.map_or(self.now, |at| at.timestamp());
        match policy::retry(self.reason, done, since, self.now, policy::base_delay()) {
            Retry::Go { attempt, limit } => {
                let recovery = Recovery::Retry { attempt, limit };
                if self.reason == RunReason::Stalled {
                    self.retry_stalled(recovery);
                    return;
                }
                let agent = self.continuing_agent();
                if self.start(agent.as_deref(), &recovery) {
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

    /// A stalled run is stopped and resumed off the sweep: stopping it can take a while, and the
    /// sweep must go on for every other card. One such recovery runs per card at a time.
    pub(super) fn retry_stalled(&self, recovery: Recovery) {
        let key = (self.card.project.as_str().to_owned(), self.card.key());
        if !IN_FLIGHT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_with(HashSet::new)
            .insert(key.clone())
        {
            return;
        }
        let (state, card) = (self.state.clone(), self.card.clone());
        let (reason, owner, progress, now) =
            (self.reason, self.owner.clone(), self.progress, self.now);
        let rows = self.rows.to_vec();
        std::thread::spawn(move || {
            let id = card.key();
            let subject = card.subject();
            eprintln!(
                "recovery: stopping the stalled run of {subject} of project {}",
                card.project.as_str()
            );
            if stalled::stop_stalled(&state, &card.project, id) {
                let step = Step {
                    state: &state,
                    card: &card,
                    reason,
                    owner,
                    rows: &rows,
                    progress,
                    now,
                };
                let agent = step.continuing_agent();
                if step.start(agent.as_deref(), &recovery) {
                    step.record(reason.as_str(), None);
                }
            } else {
                eprintln!("recovery: the stalled run of {subject} did not stop; it is tried again");
            }
            if let Some(set) = IN_FLIGHT.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                set.remove(&key);
            }
        });
    }

    /// The agent of the card's last run and the provider of its tool: the agent the card was
    /// taken away from, or the one that gives up.
    pub(super) fn last_agent(&self, files: &FileStore) -> Option<(String, Provider)> {
        let project = &self.card.project;
        let (own, own_provider) = resolve_card_agent(files, project, &self.card.task).ok()?;
        let from = self
            .state
            .runtime
            .store
            .latest_run_agent_of(project.as_str(), &self.owner)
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

    /// A usage limit or a missing sign-in: another agent takes the card over, after a short wait.
    pub(super) fn hand_over(&self) {
        let since = self.card.info.since.map_or(self.now, |at| at.timestamp());
        if self.now - since < policy::switch_delay() {
            return;
        }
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
