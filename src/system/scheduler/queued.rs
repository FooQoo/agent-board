//! The sweep releases the slots of card runs waiting for an answer and starts queued
//! card and planning runs once their agent has room.

use std::path::Path;
use std::str::FromStr;

use super::order::ORDER_COLUMNS;
use super::{Provider, RuntimeRunner, SchedulerStore};
use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::system::cleanup::fate_of_read;
use crate::system::worktree::CardFate;
use crate::system::{runs::is_run_key, store::WorkId};

impl SchedulerStore {
    /// The running sessions of board cards: work id, project, and card.
    fn running_cards(
        &self,
    ) -> Result<Vec<(WorkId, String, i64)>, crate::system::store::RuntimeError> {
        self.store.read(|connection| {
            let mut statement = connection.prepare(
                "SELECT d.work_id, b.project_id, b.task_id FROM scheduler_dispatches d
                 JOIN board_runs b ON b.work_id = d.work_id
                 WHERE d.state = 'running' AND b.task_id IS NOT NULL",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((WorkId(row.get(0)?), row.get(1)?, row.get(2)?))
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    /// The board runs that were accepted but hold no session yet, in the board's order now. A run
    /// that ended, was stopped by a person, or waits for a retry is not listed.
    fn queued_board_runs(&self) -> Result<Vec<WorkId>, crate::system::store::RuntimeError> {
        let sql = format!(
            "SELECT {ORDER_COLUMNS} FROM work_items w
                 JOIN board_runs b ON b.work_id = w.id
                 JOIN scheduler_work sw ON sw.work_id = w.id
                 WHERE b.ended_at IS NULL AND b.stopped_at IS NULL
                   AND ((b.task_id IS NOT NULL AND w.lane IN ('todo', 'doing') AND w.phase = 'ready')
                       OR (b.request_id IS NOT NULL AND w.lane = 'backlog' AND w.phase = 'requested'
                           AND sw.planning_authorized = 1))
                   AND sw.waiting_reason IS NULL
                   AND NOT EXISTS (SELECT 1 FROM scheduler_dispatches d
                                   WHERE d.work_id = w.id AND d.state != 'released')"
        );
        self.store
            .read(|connection| self.in_board_order(connection, &sql, []))
    }
}

/// Records which running card sessions wait for a person's answer, so that they stop using an
/// execution slot. A card that cannot be read is not counted as waiting.
pub(super) fn refresh_waiting(scheduler: &SchedulerStore, shared: &Path) {
    let Ok(cards) = scheduler.running_cards() else {
        return;
    };
    let files = FileStore::open(shared);
    let waiting: Vec<WorkId> = cards
        .into_iter()
        .filter(|(_, project, task)| {
            let Ok(project) = ProjectId::from_str(project) else {
                return false;
            };
            if is_run_key(*task) {
                return epic_awaits_answer(scheduler, &files, &project, *task);
            }
            // A session that waits for an answer, and the run of a card that is done,
            // archived, or deleted (the one judgment of `cleanup::fate`), hold no slot.
            let read = crate::system::runs::state::view::task(&files, &project, *task);
            read.as_ref().is_ok_and(|card| card.awaiting_answer)
                || fate_of_read(files.shared_dir(), &project, *task, &read) != CardFate::Active
        })
        .map(|(work, _, _)| work)
        .collect();
    if let Err(error) = scheduler.set_waiting(&waiting) {
        eprintln!("scheduler: recording waiting sessions failed: {error}");
    }
}

/// Whether a card of the epic whose run goes by `key` waits for an answer: the run's session then
/// waits too, and holds no slot.
fn epic_awaits_answer(
    scheduler: &SchedulerStore,
    files: &FileStore,
    project: &ProjectId,
    key: i64,
) -> bool {
    let Ok(Some(epic)) = scheduler.store.epic_of_run_key(project.as_str(), key) else {
        return false;
    };
    crate::system::runs::state::view::board(files, project).is_ok_and(|board| {
        board
            .tasks
            .iter()
            .any(|task| task.epic_id.as_deref() == Some(epic.as_str()) && task.awaiting_answer)
    })
}

/// Starts queued board runs when their agent and workspace have room.
pub(super) fn dispatch_queued(
    scheduler: &SchedulerStore,
    runner: &RuntimeRunner<'_>,
    now: i64,
    providers: &[Provider],
) {
    match scheduler.queued_board_runs() {
        Ok(queued) => {
            for work_id in queued {
                if let Err(error) = runner.dispatch_work_now(work_id, now, providers) {
                    eprintln!(
                        "scheduler: starting queued work {} failed: {error}",
                        work_id.0
                    );
                }
            }
        }
        Err(error) => eprintln!("scheduler: listing queued runs failed: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fs;
    use std::path::PathBuf;

    use crate::business::store::AgentRoles;
    use crate::system::scheduler::AgentLimit;

    use super::*;
    use crate::system::scheduler::runner::{
        AdapterError, LaunchHandle, LaunchRequest, ProbeState, ProviderAdapter,
    };
    use crate::system::scheduler::{Claim, Hold, ProcessIdentity, StoppedOutcome};
    use crate::system::{store::NewWork, store::RuntimeStore, store::WorkKind};

    /// Starts every session successfully and counts the starts.
    #[derive(Default)]
    struct Fake {
        starts: Cell<u32>,
    }

    impl ProviderAdapter for Fake {
        fn start_session(
            &self,
            _: &LaunchRequest,
            _: crate::system::scheduler::runner::Spawned<'_>,
        ) -> Result<LaunchHandle, AdapterError> {
            self.starts.set(self.starts.get() + 1);
            Ok(LaunchHandle {
                process: ProcessIdentity {
                    pid: 4000 + self.starts.get(),
                    fingerprint: "fp".into(),
                },
                native_id: None,
            })
        }

        fn probe_session(&self, _: &Claim, _: Option<&ProcessIdentity>) -> ProbeState {
            ProbeState::Unknown
        }
    }

    const P: [Provider; 1] = [Provider::ClaudeCode];

    struct Fixture {
        _root: tempfile::TempDir,
        store: RuntimeStore,
        scheduler: SchedulerStore,
        dirs: Vec<PathBuf>,
        files: FileStore,
        project: ProjectId,
        agent: String,
        rank: Cell<i64>,
    }

    impl Fixture {
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let dirs = ["a", "b", "c", "d", "e"]
                .map(|name| {
                    let dir = root.path().join(name);
                    fs::create_dir(&dir).unwrap();
                    fs::canonicalize(dir).unwrap()
                })
                .to_vec();
            let store = RuntimeStore::open(&root.path().join(crate::brand::DB_FILE)).unwrap();
            let shared = root.path().join("shared");
            let files = FileStore::open(&shared);
            let now = crate::clock::now();
            let project = files.create_project("Demo", now).unwrap().id;
            let agent = files
                .register_agent(
                    &project,
                    "Claude",
                    AgentRoles::BOTH,
                    Some("claude-code"),
                    now,
                )
                .unwrap();
            assert_eq!(agent.max_sessions.get(), 3);
            let agent = agent.id;
            files
                .update_agent(
                    &project,
                    &agent,
                    None,
                    None,
                    None,
                    std::num::NonZeroU32::new(1),
                )
                .unwrap();
            let scheduler = SchedulerStore::with_board(store.clone(), &shared);
            Self {
                _root: root,
                store,
                scheduler,
                dirs,
                files,
                project,
                agent,
                rank: Cell::new(0),
            }
        }

        fn work(&self, dir: usize, planning: bool, card: Option<i64>) -> WorkId {
            self.agent_work(dir, planning, card, Provider::ClaudeCode, &self.agent)
        }

        fn agent_work(
            &self,
            dir: usize,
            planning: bool,
            card: Option<i64>,
            provider: Provider,
            agent: &str,
        ) -> WorkId {
            self.rank.set(self.rank.get() + 1);
            let work = self
                .store
                .create_work(NewWork {
                    project_id: self.project.as_str(),
                    workspace: &self.dirs[dir],
                    kind: WorkKind::Task,
                    parent_epic_id: None,
                    title: "work",
                    rank: self.rank.get(),
                })
                .unwrap()
                .id;
            self.scheduler
                .configure_agent_work(work, provider, planning, Some(agent))
                .unwrap();
            if !planning {
                self.store
                    .authorize_direct_execution(work, b"brief", "human", 1)
                    .unwrap();
            }
            if let Some(card) = card {
                self.store
                    .link_board_run(work, self.project.as_str(), card)
                    .unwrap();
            }
            work
        }

        /// The run of a board card as the board queues it: with no agent kept, so it starts as
        /// the card's agent.
        fn work_for_card(&self, dir: usize, card: i64) -> WorkId {
            self.rank.set(self.rank.get() + 1);
            let work = self
                .store
                .create_work(NewWork {
                    project_id: self.project.as_str(),
                    workspace: &self.dirs[dir],
                    kind: WorkKind::Task,
                    parent_epic_id: None,
                    title: "card",
                    rank: self.rank.get(),
                })
                .unwrap()
                .id;
            self.scheduler
                .configure_agent_work(work, Provider::ClaudeCode, false, None)
                .unwrap();
            self.store
                .authorize_direct_execution(work, b"brief", "human", 1)
                .unwrap();
            self.store
                .link_board_run(work, self.project.as_str(), card)
                .unwrap();
            work
        }

        /// A request sent from the board, for the card `target` or, with `None`, for no card.
        fn request(&self, target: Option<i64>) -> String {
            self.files
                .send_request(
                    &self.project,
                    crate::business::decisions::SendRequestInput {
                        text: "Plan this".into(),
                        target,
                        ..Default::default()
                    },
                    crate::clock::now(),
                )
                .unwrap()
                .id
        }

        /// The planning run of a request that names no card ("Ask AI" with no card), as the
        /// board queues it for `agent`.
        fn request_plan(&self, dir: usize, agent: &str) -> WorkId {
            let request = self.request(None);
            self.linked_plan(dir, agent, &request)
        }

        /// The planning run linked to the request `request`.
        fn linked_plan(&self, dir: usize, agent: &str, request: &str) -> WorkId {
            let work = self.agent_work(dir, true, None, Provider::ClaudeCode, agent);
            self.store
                .link_request_run(work, self.project.as_str(), request, "plan", "{}")
                .unwrap();
            work
        }

        /// A card created on the board, for a note to name.
        fn card(&self) -> i64 {
            self.files
                .create_task(
                    &self.project,
                    crate::domain::NewTask {
                        title: "Card".into(),
                        description:
                            "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\nx\n"
                                .into(),
                        assignee: crate::domain::Assignee::Ai,
                        actor: crate::domain::Actor::Human,
                        draft: None,
                    },
                    crate::clock::now(),
                )
                .unwrap()
                .id
        }

        fn hold(&self, dir: usize) -> Option<Hold> {
            self.scheduler
                .run_hold(&self.project, &self.agent, &self.dirs[dir])
                .unwrap()
        }
    }

    #[test]
    fn a_plan_for_no_request_and_card_runs_share_only_their_own_agents_execution_limit() {
        // A plan that is not the plan of a request with no card takes an execution slot.
        let fx = Fixture::new();
        let adapter = Fake::default();
        let runner = RuntimeRunner::new(&fx.store, &fx.scheduler, &adapter);
        let providers = [Provider::ClaudeCode, Provider::Codex];
        let plan = fx.work(0, true, None);
        let card = fx.work(0, false, Some(1));
        let waiting = fx.work(1, false, Some(2));
        let plan_claim = runner
            .dispatch_work_now(plan, 10, &providers)
            .unwrap()
            .unwrap();
        assert!(
            runner
                .dispatch_work_now(card, 10, &providers)
                .unwrap()
                .is_none()
        );
        // Changing the agent's setting takes effect for work that was already queued.
        fx.files
            .update_agent(
                &fx.project,
                &fx.agent,
                None,
                None,
                None,
                std::num::NonZeroU32::new(2),
            )
            .unwrap();
        assert!(
            runner
                .dispatch_work_now(card, 11, &providers)
                .unwrap()
                .is_some()
        );
        assert_eq!(
            fx.scheduler.queued_agent_limit(waiting).unwrap(),
            Some(AgentLimit {
                name: "Claude".into(),
                limit: 2
            }),
        );
        assert!(
            runner
                .dispatch_work_now(waiting, 11, &providers)
                .unwrap()
                .is_none()
        );
        assert!(
            runner
                .dispatch_work_now(fx.work(1, true, None), 11, &providers)
                .unwrap()
                .is_none()
        );

        for (dir, name, tool, provider) in [
            (2, "Codex", "codex", Provider::Codex),
            (3, "Other Claude", "claude-code", Provider::ClaudeCode),
        ] {
            let other = fx
                .files
                .register_agent(
                    &fx.project,
                    name,
                    AgentRoles::BOTH,
                    Some(tool),
                    crate::clock::now(),
                )
                .unwrap();
            let work = fx.agent_work(dir, false, Some(dir as i64 + 1), provider, &other.id);
            assert!(
                runner
                    .dispatch_work_now(work, 11, &providers)
                    .unwrap()
                    .is_some()
            );
        }

        fx.scheduler
            .confirm_stopped(&plan_claim, StoppedOutcome::Planned)
            .unwrap();
        dispatch_queued(&fx.scheduler, &runner, 12, &providers);
        assert!(fx.scheduler.queued_board_runs().unwrap().is_empty());
        assert_eq!(adapter.starts.get(), 5);
    }

    #[test]
    fn an_agent_with_three_slots_runs_three_plans_and_three_runs_at_once() {
        let fx = Fixture::new();
        let agent = fx
            .files
            .register_agent(
                &fx.project,
                "Planner",
                AgentRoles::BOTH,
                Some("claude-code"),
                crate::clock::now(),
            )
            .unwrap();
        let adapter = Fake::default();
        let runner = RuntimeRunner::new(&fx.store, &fx.scheduler, &adapter);
        for dir in 0..3 {
            let plan = fx.request_plan(dir, &agent.id);
            assert!(runner.dispatch_work_now(plan, 10, &P).unwrap().is_some());
        }
        // The plans fill the plan slots only: three card runs of the same agent still start.
        for dir in 0..3 {
            let run = fx.agent_work(
                dir,
                false,
                Some(dir as i64 + 1),
                Provider::ClaudeCode,
                &agent.id,
            );
            assert!(runner.dispatch_work_now(run, 10, &P).unwrap().is_some());
        }
        let fourth_plan = fx.request_plan(3, &agent.id);
        let fourth_run = fx.agent_work(4, false, Some(4), Provider::ClaudeCode, &agent.id);
        dispatch_queued(&fx.scheduler, &runner, 11, &P);
        assert_eq!(adapter.starts.get(), 6);
        assert_eq!(
            fx.scheduler.queued_board_runs().unwrap(),
            vec![fourth_plan, fourth_run]
        );
    }

    #[test]
    fn a_full_kind_of_slot_holds_back_only_its_own_runs_until_one_of_them_ends() {
        // The fixture's agent has a limit of 1.
        let fx = Fixture::new();
        let adapter = Fake::default();
        let runner = RuntimeRunner::new(&fx.store, &fx.scheduler, &adapter);
        let plan = fx.request_plan(0, &fx.agent);
        let plan_claim = runner.dispatch_work_now(plan, 10, &P).unwrap().unwrap();
        // The plan slot is full: the next plan waits, and says for which agent and limit.
        let next_plan = fx.request_plan(1, &fx.agent);
        assert!(
            runner
                .dispatch_work_now(next_plan, 10, &P)
                .unwrap()
                .is_none()
        );
        assert_eq!(
            fx.scheduler.queued_agent_limit(next_plan).unwrap(),
            Some(AgentLimit {
                name: "Claude".into(),
                limit: 1
            })
        );
        // The execution slot is still free: a card's run starts beside the plan.
        let run = fx.work(2, false, Some(1));
        assert_eq!(fx.hold(2), None);
        let run_claim = runner.dispatch_work_now(run, 10, &P).unwrap().unwrap();
        let next_run = fx.work(3, false, Some(2));
        assert!(matches!(fx.hold(3), Some(Hold::Capacity(_))));
        assert!(fx.scheduler.queued_agent_limit(next_run).unwrap().is_some());

        // The run ends: the queued run starts, and the queued plan still waits.
        fx.scheduler
            .confirm_stopped(&run_claim, StoppedOutcome::Verify)
            .unwrap();
        dispatch_queued(&fx.scheduler, &runner, 11, &P);
        assert_eq!(adapter.starts.get(), 3);
        assert_eq!(fx.scheduler.queued_board_runs().unwrap(), vec![next_plan]);

        // The plan ends at its questions: its slot is free, and the queued plan starts.
        fx.scheduler
            .confirm_stopped(&plan_claim, StoppedOutcome::Planned)
            .unwrap();
        dispatch_queued(&fx.scheduler, &runner, 12, &P);
        assert_eq!(adapter.starts.get(), 4);
        assert!(fx.scheduler.queued_board_runs().unwrap().is_empty());
    }

    #[test]
    fn a_plan_that_revises_a_card_for_a_note_takes_an_execution_slot() {
        let fx = Fixture::new();
        let adapter = Fake::default();
        let runner = RuntimeRunner::new(&fx.store, &fx.scheduler, &adapter);
        let note = fx.request(Some(fx.card()));
        let revise = fx.linked_plan(0, &fx.agent, &note);
        runner.dispatch_work_now(revise, 10, &P).unwrap().unwrap();
        // The note's plan holds the execution slot, as before plans had slots of their own.
        let run = fx.work(1, false, Some(100));
        assert!(runner.dispatch_work_now(run, 10, &P).unwrap().is_none());
        // A request with no card plans in its own slot.
        let plan = fx.request_plan(2, &fx.agent);
        assert!(runner.dispatch_work_now(plan, 10, &P).unwrap().is_some());
    }

    #[test]
    fn a_session_waiting_for_an_answer_gives_back_its_slot_but_not_its_workspace() {
        let fx = Fixture::new();
        let adapter = Fake::default();
        let runner = RuntimeRunner::new(&fx.store, &fx.scheduler, &adapter);
        let first = fx.work(0, false, Some(1));
        runner.dispatch_work_now(first, 10, &P).unwrap().unwrap();
        let other = fx.work(1, false, Some(2));
        assert!(matches!(fx.hold(1), Some(Hold::Capacity(_))));
        assert!(runner.dispatch_work_now(other, 11, &P).unwrap().is_none());

        fx.scheduler.set_waiting(&[first]).unwrap();
        assert_eq!(fx.hold(1), None);
        // The waiting session may have edited its workspace, so that stays held.
        assert!(matches!(fx.hold(0), Some(Hold::Capacity(_))));
        assert!(runner.dispatch_work_now(other, 12, &P).unwrap().is_some());
    }

    #[test]
    fn a_queued_run_starts_when_the_running_session_ends() {
        let fx = Fixture::new();
        let adapter = Fake::default();
        let runner = RuntimeRunner::new(&fx.store, &fx.scheduler, &adapter);
        let first = fx.work(0, false, Some(1));
        let claim = runner.dispatch_work_now(first, 10, &P).unwrap().unwrap();
        let queued = fx.work(0, false, Some(2));
        assert!(matches!(fx.hold(0), Some(Hold::Capacity(_))));

        dispatch_queued(&fx.scheduler, &runner, 11, &P);
        assert_eq!(adapter.starts.get(), 1, "the slot is still taken");
        assert_eq!(fx.scheduler.queued_board_runs().unwrap(), vec![queued]);

        fx.scheduler
            .confirm_stopped(&claim, StoppedOutcome::Verify)
            .unwrap();
        dispatch_queued(&fx.scheduler, &runner, 12, &P);
        assert_eq!(adapter.starts.get(), 2);
        assert!(fx.scheduler.queued_board_runs().unwrap().is_empty());
    }

    #[test]
    fn a_queued_card_run_starts_as_the_agent_its_card_has_when_it_starts() {
        let fx = Fixture::new();
        let adapter = Fake::default();
        let runner = RuntimeRunner::new(&fx.store, &fx.scheduler, &adapter);
        let now = crate::clock::now();
        let card = fx
            .files
            .create_task(
                &fx.project,
                crate::domain::NewTask {
                    title: "Card".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\nx\n"
                        .into(),
                    assignee: crate::domain::Assignee::Ai,
                    actor: crate::domain::Actor::Human,
                    draft: None,
                },
                now,
            )
            .unwrap()
            .id;
        let other = fx
            .files
            .register_agent(
                &fx.project,
                "Codex",
                AgentRoles::BOTH,
                Some("claude-code"),
                now,
            )
            .unwrap()
            .id;
        // The first agent's one slot is taken, so the card's run waits to start.
        let busy = fx.work(1, false, Some(card + 100));
        runner.dispatch_work_now(busy, 10, &P).unwrap().unwrap();
        // A card's run keeps no agent of its own.
        let queued = fx.work_for_card(0, card);
        assert!(fx.scheduler.queued_agent_limit(queued).unwrap().is_some());

        // The card is given to the other agent while its run waits: the run starts as that agent.
        fx.files
            .assign_task_agent(
                &fx.project,
                card,
                Some(&other),
                &crate::system::runs::state::overlay_tasks,
                now,
            )
            .unwrap();
        assert!(fx.scheduler.queued_agent_limit(queued).unwrap().is_none());
        let claim = runner.dispatch_work_now(queued, 11, &P).unwrap().unwrap();
        assert_eq!(
            fx.store.attempt_agent(claim.attempt_id).unwrap().as_deref(),
            Some(other.as_str())
        );
    }

    #[test]
    fn queued_runs_start_in_the_order_a_person_gives_their_cards_while_they_wait() {
        let fx = Fixture::new();
        let adapter = Fake::default();
        let runner = RuntimeRunner::new(&fx.store, &fx.scheduler, &adapter);
        let card = |title: &str| {
            fx.files
                .create_task(
                    &fx.project,
                    crate::domain::NewTask {
                        title: title.into(),
                        description:
                            "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\nx\n"
                                .into(),
                        assignee: crate::domain::Assignee::Ai,
                        actor: crate::domain::Actor::Human,
                        draft: None,
                    },
                    crate::clock::now(),
                )
                .unwrap()
                .id
        };
        let (first, second) = (card("First"), card("Second"));
        // The agent's one slot is taken, so both runs wait, queued in the cards' order.
        let busy = fx.work(2, false, Some(first + 100));
        let claim = runner.dispatch_work_now(busy, 10, &P).unwrap().unwrap();
        let first_run = fx.work_for_card(0, first);
        let second_run = fx.work_for_card(1, second);
        assert_eq!(
            fx.scheduler.queued_board_runs().unwrap(),
            vec![first_run, second_run]
        );

        fx.files
            .reorder_task(&fx.project, second, Some(first))
            .unwrap();
        assert_eq!(
            fx.scheduler.queued_board_runs().unwrap(),
            vec![second_run, first_run]
        );
        fx.scheduler
            .confirm_stopped(&claim, StoppedOutcome::Verify)
            .unwrap();
        dispatch_queued(&fx.scheduler, &runner, 11, &P);
        assert_eq!(fx.scheduler.queued_board_runs().unwrap(), vec![first_run]);
    }

    #[test]
    fn a_canceled_card_run_is_not_started_from_the_queue() {
        let fx = Fixture::new();
        let canceled = fx.work(0, false, Some(1));
        assert_eq!(fx.scheduler.queued_board_runs().unwrap(), vec![canceled]);
        let replaced = crate::system::cleanup::RunEnd::Replaced;
        assert!(fx.store.finish_run(canceled, 2, replaced).unwrap());
        assert!(fx.scheduler.queued_board_runs().unwrap().is_empty());
    }
}
