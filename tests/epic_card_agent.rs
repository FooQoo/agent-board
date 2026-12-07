//! The cards of an epic share one agent: changing the agent of one card changes every open AI card
//! of its epic in one change, leaves Done, archived, and person cards alone, and is refused while a
//! card of the epic is running. A card outside an epic changes alone.

use board_core::business::store::model::{NewEpic, TaskView};
use board_core::business::store::validate::EpicId;
use board_core::business::store::{AgentRoles, FileStore};
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState};
use board_core::error::CliError;
use chrono::{DateTime, TimeZone, Utc};

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 9, 0, 0).unwrap()
}

fn ctx() -> ChangeContext {
    ChangeContext {
        actor: Actor::Human,
        reason: String::new(),
    }
}

struct Fx {
    _root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
    epic: EpicId,
    /// The default agent, then a second one named "Other".
    a: String,
    b: String,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Alpha", t0()).unwrap().id;
    store
        .create_epic(
            &project,
            NewEpic {
                id: "SHIP".into(),
                name: "Ship".into(),
                color: None,
                draft: None,
                document: None,
            },
            t0(),
        )
        .unwrap();
    let mut fx = Fx {
        _root: root,
        store,
        project,
        epic: EpicId::normalize("SHIP").unwrap(),
        a: String::new(),
        b: String::new(),
    };
    // The first AI task creates the default agent.
    fx.task("first", Assignee::Ai, Column::Todo, false);
    fx.a = fx.store.list_agents(&fx.project).unwrap()[0].id.clone();
    fx.b = fx
        .store
        .register_agent(&fx.project, "Other", AgentRoles::NONE, None, t0())
        .unwrap()
        .id;
    fx
}

impl Fx {
    fn task(&self, title: &str, assignee: Assignee, lane: Column, in_epic: bool) -> i64 {
        self.task_with_body(title, "", assignee, lane, in_epic)
    }

    /// A card whose body sets the language of its history.
    fn task_with_body(
        &self,
        title: &str,
        body: &str,
        assignee: Assignee,
        lane: Column,
        in_epic: bool,
    ) -> i64 {
        // An AI card needs an acceptance condition to leave the Backlog.
        let description = if assignee == Assignee::Ai {
            let prose = if body.is_empty() { "Do it." } else { body };
            format!(
                "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\n{prose}\n"
            )
        } else {
            body.into()
        };
        let id = self
            .store
            .create_task(
                &self.project,
                NewTask {
                    title: title.into(),
                    description,
                    assignee,
                    actor: Actor::Human,
                    draft: None,
                },
                t0(),
            )
            .unwrap()
            .id;
        if lane != Column::Todo {
            self.store
                .move_work_task_for_user(&self.project, id, lane, ctx(), t0())
                .unwrap();
        }
        if in_epic {
            self.store
                .set_task_epic(&self.project, id, Some(&self.epic), Actor::Human, t0())
                .unwrap();
        }
        id
    }

    fn view(&self, id: i64) -> TaskView {
        self.store.task(&self.project, id).unwrap()
    }

    fn agent_of(&self, id: i64) -> Option<String> {
        self.view(id).agent_id
    }

    fn last_reason(&self, id: i64) -> String {
        self.view(id)
            .history
            .last()
            .map(|entry| entry.reason.clone())
            .unwrap_or_default()
    }

    /// An epic with a Todo card, a Doing card, a Done card, an archived card, and a person's card,
    /// and a card outside the epic. Returns their IDs in that order.
    fn board(&self) -> [i64; 6] {
        let todo = self.task("todo", Assignee::Ai, Column::Todo, true);
        let doing = self.task("doing", Assignee::Ai, Column::Doing, true);
        let done = self.task("done", Assignee::Ai, Column::Done, true);
        let archived = self.task("archived", Assignee::Ai, Column::Done, true);
        self.store
            .archive_task(&self.project, archived, t0())
            .unwrap();
        let person = self.task("person", Assignee::Human, Column::Todo, true);
        let outside = self.task("outside", Assignee::Ai, Column::Todo, false);
        [todo, doing, done, archived, person, outside]
    }
}

#[test]
fn a_change_of_one_card_gives_every_open_card_of_the_epic_the_same_agent() {
    let fx = fx();
    let [todo, doing, done, archived, person, outside] = fx.board();
    let before: Vec<usize> = [done, archived, person, outside]
        .iter()
        .map(|id| fx.view(*id).history.len())
        .collect();

    fx.store
        .assign_task_agent(
            &fx.project,
            todo,
            Some(&fx.b),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();

    assert_eq!(fx.agent_of(todo).as_deref(), Some(fx.b.as_str()));
    assert_eq!(fx.agent_of(doing).as_deref(), Some(fx.b.as_str()));
    // Done, archived, person cards, and a card outside the epic stay as they were.
    assert_eq!(fx.agent_of(done).as_deref(), Some(fx.a.as_str()));
    assert_eq!(fx.agent_of(archived).as_deref(), Some(fx.a.as_str()));
    assert_eq!(fx.agent_of(person), None);
    assert_eq!(fx.agent_of(outside).as_deref(), Some(fx.a.as_str()));
    let after: Vec<usize> = [done, archived, person, outside]
        .iter()
        .map(|id| fx.view(*id).history.len())
        .collect();
    assert_eq!(before, after);

    // The card that was changed says so; the card that followed it says why, once.
    assert!(
        fx.last_reason(todo).contains("Other"),
        "{}",
        fx.last_reason(todo)
    );
    let followed = fx.view(doing).history;
    let entries = followed
        .iter()
        .filter(|entry| {
            entry
                .reason
                .contains("A card of the epic changed its agent")
        })
        .count();
    assert_eq!(entries, 1);
    assert_eq!(
        fx.last_reason(doing),
        "A card of the epic changed its agent, so the agent is now Other."
    );
    assert_eq!(fx.view(doing).assignment_generation, 2);
}

#[test]
fn the_history_of_a_card_that_follows_is_in_the_board_language() {
    let fx = fx();
    let todo = fx.task("todo", Assignee::Ai, Column::Todo, true);
    let other = fx.task_with_body("other", "作業の本文。", Assignee::Ai, Column::Todo, true);
    fx.store
        .assign_task_agent(
            &fx.project,
            todo,
            Some(&fx.b),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    assert_eq!(
        fx.last_reason(other),
        "エピックのカードの担当が変わったため、担当を Other にしました"
    );
}

#[test]
fn a_running_card_of_the_epic_refuses_the_change_and_nothing_moves() {
    let fx = fx();
    let [todo, doing, ..] = fx.board();
    fx.store
        .set_agent_status(&fx.project, doing, RunState::Running, ctx(), t0())
        .unwrap();
    let before = (fx.view(todo), fx.view(doing));

    let refused = fx.store.assign_task_agent(
        &fx.project,
        todo,
        Some(&fx.b),
        &board_core::system::runs::state::overlay_tasks,
        t0(),
    );

    match refused {
        Err(CliError::EpicCardRunning { id }) => assert_eq!(id, doing),
        other => panic!("expected epic_card_running, got {other:?}"),
    }
    let error = CliError::EpicCardRunning { id: doing };
    assert_eq!(error.code(), "epic_card_running");
    assert_eq!(error.message(), format!("Card #{doing} is running."));
    assert_eq!((fx.view(todo), fx.view(doing)), before);
}

#[test]
fn a_card_outside_an_epic_and_a_done_card_change_alone() {
    let fx = fx();
    let [todo, doing, done, _, _, outside] = fx.board();
    // A card outside an epic changes alone, as before.
    fx.store
        .assign_task_agent(
            &fx.project,
            outside,
            Some(&fx.b),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    assert_eq!(fx.agent_of(outside).as_deref(), Some(fx.b.as_str()));
    assert_eq!(fx.agent_of(todo).as_deref(), Some(fx.a.as_str()));
    // A Done card of the epic is no longer the run's to do, so it changes alone too.
    fx.store
        .assign_task_agent(
            &fx.project,
            done,
            Some(&fx.b),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    assert_eq!(fx.agent_of(done).as_deref(), Some(fx.b.as_str()));
    assert_eq!(fx.agent_of(todo).as_deref(), Some(fx.a.as_str()));
    assert_eq!(fx.agent_of(doing).as_deref(), Some(fx.a.as_str()));
}

#[test]
fn giving_a_card_the_agent_it_has_still_lines_the_epic_up() {
    let fx = fx();
    let first = fx.task("first", Assignee::Ai, Column::Todo, false);
    fx.store
        .assign_task_agent(
            &fx.project,
            first,
            Some(&fx.b),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    fx.store
        .set_task_epic(&fx.project, first, Some(&fx.epic), Actor::Human, t0())
        .unwrap();
    let second = fx.task("second", Assignee::Ai, Column::Todo, true);
    let history = fx.view(first).history.len();
    fx.store
        .assign_task_agent(
            &fx.project,
            first,
            Some(&fx.b),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    assert_eq!(fx.agent_of(second).as_deref(), Some(fx.b.as_str()));
    assert_eq!(fx.view(first).history.len(), history);
}
