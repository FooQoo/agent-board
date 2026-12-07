//! The periodic progress note: an AI task running in Doing is nudged to record what it has
//! confirmed once its history has been quiet for 30 minutes, and only the agent it is assigned to
//! now is nudged. Time is injected through the `fetched_at` of the progress table, never slept.

use board_core::business::progress::{self, Include};
use board_core::business::store::{AgentScope, FileStore};
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState};
use chrono::{DateTime, Duration, TimeZone, Utc};

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 29, 9, 0, 0).unwrap()
}

fn ctx(actor: Actor) -> ChangeContext {
    ChangeContext {
        actor,
        reason: String::new(),
    }
}

struct Fx {
    _root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
    a: String,
    b: String,
    id: i64,
}

/// A task running in Doing since `t0`, assigned to the default agent `a`; `b` is a second agent.
fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Alpha", t0()).unwrap().id;
    let id = store
        .create_task(
            &project,
            NewTask {
                title: "work".into(),
                description:
                    "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\nWork.\n"
                        .into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            t0(),
        )
        .unwrap()
        .id;
    let a = store.list_agents(&project).unwrap()[0].id.clone();
    let b = store
        .register_agent(
            &project,
            "Other",
            board_core::business::store::AgentRoles::NONE,
            None,
            t0(),
        )
        .unwrap()
        .id;
    store
        .move_work_task_for_user(&project, id, Column::Doing, ctx(Actor::Human), t0())
        .unwrap();
    store
        .set_agent_status(&project, id, RunState::Running, ctx(Actor::Human), t0())
        .unwrap();
    Fx {
        _root: root,
        store,
        project,
        a,
        b,
        id,
    }
}

impl Fx {
    /// The stale-running reminders the session of `agent` sees at `now`.
    fn nudges(&self, agent: &str, now: DateTime<Utc>) -> usize {
        let snapshot = self.store.board(&self.project).unwrap();
        let scope = AgentScope {
            agent: agent.to_string(),
            execution_agent: Some(self.a.clone()),
            cards: None,
        };
        progress::build_scoped(
            &snapshot,
            self.store.shared_dir(),
            now,
            Include::default(),
            None,
            Some(&scope),
        )
        .reminders
        .iter()
        .filter(|r| r.rule == "stale-running" && r.task_id == Some(self.id))
        .count()
    }

    fn note(&self, at: DateTime<Utc>) {
        self.store
            .add_history(&self.project, self.id, Some("confirmed progress"), at)
            .unwrap();
    }
}

#[test]
fn the_nudge_starts_after_thirty_quiet_minutes() {
    let fx = fx();
    assert_eq!(
        fx.nudges(&fx.a, t0() + Duration::minutes(30)),
        0,
        "boundary"
    );
    assert_eq!(fx.nudges(&fx.a, t0() + Duration::minutes(31)), 1);
}

#[test]
fn a_recorded_note_restarts_the_thirty_minutes() {
    let fx = fx();
    fx.note(t0() + Duration::minutes(40));
    assert_eq!(fx.nudges(&fx.a, t0() + Duration::minutes(69)), 0);
    assert_eq!(fx.nudges(&fx.a, t0() + Duration::minutes(71)), 1);
}

#[test]
fn a_former_assignee_is_not_nudged_after_the_hand_over() {
    let fx = fx();
    let late = t0() + Duration::minutes(90);
    assert_eq!(fx.nudges(&fx.a, late), 1);
    // A hand-over pauses the run and writes a history entry; the new agent then resumes it.
    let handed = t0() + Duration::minutes(91);
    fx.store
        .assign_task_agent(
            &fx.project,
            fx.id,
            Some(&fx.b),
            &board_core::system::runs::state::overlay_tasks,
            handed,
        )
        .unwrap();
    assert_eq!(fx.nudges(&fx.a, handed), 0, "paused by the hand-over");
    fx.store
        .set_agent_status(
            &fx.project,
            fx.id,
            RunState::Running,
            ctx(Actor::Human),
            handed,
        )
        .unwrap();
    let later = t0() + Duration::minutes(130);
    assert_eq!(fx.nudges(&fx.a, later), 0, "the former assignee");
    assert_eq!(fx.nudges(&fx.b, later), 1, "the new assignee");
}

#[test]
fn nobody_is_nudged_once_the_work_stopped() {
    let fx = fx();
    let late = t0() + Duration::minutes(90);
    assert_eq!(fx.nudges(&fx.a, late), 1);
    fx.store
        .set_agent_status(
            &fx.project,
            fx.id,
            RunState::Paused,
            ctx(Actor::Human),
            late,
        )
        .unwrap();
    assert_eq!(fx.nudges(&fx.a, late + Duration::minutes(60)), 0, "paused");
}
