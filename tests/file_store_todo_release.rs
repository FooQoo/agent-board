//! A card that enters Todo with no planned version is planned for the project's release version
//! of that moment: by a send of one card, a person's send of a selection, an epic's send, a move
//! back to Todo, and a create straight in Todo. A plan the card has, or one given at create, is
//! kept; with no release version the card stays unplanned. Every test uses a temporary data area.

use std::path::PathBuf;

use board_core::business::store::FileStore;
use board_core::business::store::model::{NewEpic, TaskView};
use board_core::business::store::validate::EpicId;
use board_core::business::tasks::TaskCreate;
use board_core::business::versions::VersionChoice;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use chrono::{DateTime, TimeZone, Utc};

fn at(minute: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 9, 3, minute, 0).unwrap()
}

const BODY: &str = "---\nacceptance:\n  - id: AC-1\n    text: The thing works.\n    done: false\n---\n\nDo the work.\n";

struct Fixture {
    _root: tempfile::TempDir,
    shared: PathBuf,
    store: FileStore,
    project: ProjectId,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    let store = FileStore::open(&shared);
    let project = store.create_project("Alpha", at(0)).unwrap().id;
    Fixture {
        _root: root,
        shared,
        store,
        project,
    }
}

fn person() -> ChangeContext {
    ChangeContext {
        actor: Actor::Human,
        reason: String::new(),
    }
}

impl Fixture {
    fn create(
        &self,
        title: &str,
        lane: Column,
        epic: Option<&EpicId>,
        plan: Option<VersionChoice>,
    ) -> TaskView {
        self.store
            .create_task_with(
                &self.project,
                TaskCreate {
                    task: NewTask {
                        title: title.into(),
                        description: BODY.into(),
                        assignee: Assignee::Ai,
                        actor: Actor::Human,
                        draft: None,
                    },
                    lane,
                    epic: epic.cloned(),
                    plan,
                },
                at(1),
            )
            .unwrap()
    }

    fn backlog(&self, title: &str) -> TaskView {
        self.create(title, Column::Backlog, None, None)
    }

    fn release(&self, name: Option<&str>) {
        self.store
            .set_release_version(&self.project, name, at(1))
            .unwrap();
    }

    fn planned(&self, id: i64) -> Option<String> {
        self.store.task(&self.project, id).unwrap().planned_version
    }

    fn md(&self, id: i64) -> String {
        std::fs::read_to_string(
            self.shared
                .join("projects")
                .join(self.project.as_str())
                .join(format!("tasks/{id}/TASK.md")),
        )
        .unwrap()
    }

    fn history_len(&self, id: i64) -> usize {
        self.store.task(&self.project, id).unwrap().history.len()
    }

    fn epic(&self, id: &str) -> EpicId {
        self.store
            .create_epic(
                &self.project,
                NewEpic {
                    id: id.into(),
                    name: id.into(),
                    color: None,
                    draft: None,
                    document: None,
                },
                at(1),
            )
            .unwrap();
        EpicId::normalize(id).unwrap()
    }
}

#[test]
fn a_send_of_one_card_plans_an_unplanned_card_for_the_release_version() {
    let f = fixture();
    f.store.add_version(&f.project, "v1.0.0", at(1)).unwrap();
    let unplanned = f.backlog("Unplanned");
    let planned = f.create(
        "Planned",
        Column::Backlog,
        None,
        Some(VersionChoice::Named("v1.0.0".into())),
    );
    f.release(Some("v2.0.0"));
    // A Backlog card is not planned by being created there.
    assert_eq!(f.planned(unplanned.id), None);

    f.store
        .send_task(&f.project, unplanned.id, &person(), false, at(2))
        .unwrap();
    f.store
        .send_task(&f.project, planned.id, &person(), false, at(2))
        .unwrap();
    assert_eq!(f.planned(unplanned.id).as_deref(), Some("v2.0.0"));
    assert!(f.md(unplanned.id).contains("plannedVersion: v2.0.0"));
    assert!(
        f.store
            .task(&f.project, unplanned.id)
            .unwrap()
            .history
            .iter()
            .any(|h| h.reason.contains("from none to v2.0.0"))
    );
    assert_eq!(f.planned(planned.id).as_deref(), Some("v1.0.0"));

    // A retry of a card that is already in Todo changes nothing and records nothing.
    let before = f.history_len(unplanned.id);
    let retry = f
        .store
        .send_task(&f.project, unplanned.id, &person(), false, at(3))
        .unwrap();
    assert!(!retry.changed);
    assert_eq!(f.history_len(unplanned.id), before);

    // Switching the release version later leaves the stored name.
    f.release(Some("v3.0.0"));
    assert_eq!(f.planned(unplanned.id).as_deref(), Some("v2.0.0"));
}

#[test]
fn a_move_to_todo_plans_the_card_and_other_lanes_do_not() {
    let f = fixture();
    f.release(Some("v1.0.0"));
    let card = f.backlog("Card");
    f.store
        .move_work_task_for_user(&f.project, card.id, Column::Todo, person(), at(2))
        .unwrap();
    assert_eq!(f.planned(card.id).as_deref(), Some("v1.0.0"));

    // Cleared on purpose, the card goes to Doing and back: only the move into Todo plans it.
    f.store
        .set_task_planned_version(
            &f.project,
            card.id,
            &VersionChoice::Unset,
            Actor::Human,
            at(3),
        )
        .unwrap();
    f.release(Some("v1.1.0"));
    f.store
        .move_work_task_for_user(&f.project, card.id, Column::Doing, person(), at(4))
        .unwrap();
    assert_eq!(f.planned(card.id), None);
    f.store
        .move_work_task_for_user(&f.project, card.id, Column::Todo, person(), at(5))
        .unwrap();
    assert_eq!(f.planned(card.id).as_deref(), Some("v1.1.0"));
}

#[test]
fn without_a_release_version_cards_enter_todo_unplanned() {
    let f = fixture();
    let card = f.backlog("Card");
    f.store
        .send_task(&f.project, card.id, &person(), false, at(2))
        .unwrap();
    assert_eq!(f.planned(card.id), None);
    assert!(!f.md(card.id).contains("plannedVersion"));
    let created = f.create("Created", Column::Todo, None, None);
    assert_eq!(created.planned_version, None);
}

#[test]
fn a_person_send_of_a_selection_and_an_epic_send_plan_only_unplanned_cards() {
    let f = fixture();
    f.store.add_version(&f.project, "v0.9.0", at(1)).unwrap();
    f.release(Some("v1.0.0"));
    let hotl = f.epic("HOTL");
    let a = f.create("A", Column::Backlog, Some(&hotl), None);
    let b = f.create(
        "B",
        Column::Backlog,
        Some(&hotl),
        Some(VersionChoice::Named("v0.9.0".into())),
    );
    let alone = f.backlog("Alone");
    let sent = f
        .store
        .send_tasks_with_epics(&f.project, &[a.id, alone.id], false, at(2))
        .unwrap();
    assert_eq!(sent.value.sent.len(), 3);
    assert_eq!(f.planned(a.id).as_deref(), Some("v1.0.0"));
    assert_eq!(f.planned(b.id).as_deref(), Some("v0.9.0"));
    assert_eq!(f.planned(alone.id).as_deref(), Some("v1.0.0"));

    let later = f.epic("LATER");
    let c = f.create("C", Column::Backlog, Some(&later), None);
    let d = f.create(
        "D",
        Column::Backlog,
        Some(&later),
        Some(VersionChoice::Named("v0.9.0".into())),
    );
    f.release(Some("v1.1.0"));
    f.store
        .send_epic(&f.project, &later, None, Actor::Human, false, "", at(3))
        .unwrap();
    assert_eq!(f.planned(c.id).as_deref(), Some("v1.1.0"));
    assert_eq!(f.planned(d.id).as_deref(), Some("v0.9.0"));
    // The earlier cards keep the version they were given.
    assert_eq!(f.planned(a.id).as_deref(), Some("v1.0.0"));
}

#[test]
fn a_refused_send_plans_nothing() {
    let f = fixture();
    f.release(Some("v1.0.0"));
    let epic = f.epic("HOTL");
    let draft = f
        .store
        .create_task_with(
            &f.project,
            TaskCreate {
                task: NewTask {
                    title: "Draft".into(),
                    description: BODY.into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: Some(board_core::domain::Draft::Human),
                },
                lane: Column::Backlog,
                epic: Some(epic.clone()),
                plan: None,
            },
            at(1),
        )
        .unwrap();
    let other = f.create("Other", Column::Backlog, Some(&epic), None);
    assert!(
        f.store
            .send_epic(&f.project, &epic, None, Actor::Human, false, "", at(2))
            .is_err()
    );
    assert_eq!(f.planned(draft.id), None);
    assert_eq!(f.planned(other.id), None);
}

#[test]
fn a_create_in_todo_takes_the_release_version_unless_a_plan_is_given() {
    let f = fixture();
    f.store.add_version(&f.project, "v0.9.0", at(1)).unwrap();
    f.release(Some("v1.0.0"));
    let plain = f.create("Plain", Column::Todo, None, None);
    assert_eq!(plain.planned_version.as_deref(), Some("v1.0.0"));
    assert!(f.md(plain.id).contains("plannedVersion: v1.0.0"));
    let named = f.create(
        "Named",
        Column::Todo,
        None,
        Some(VersionChoice::Named("v0.9.0".into())),
    );
    assert_eq!(named.planned_version.as_deref(), Some("v0.9.0"));
    let unplanned = f.create("Unplanned", Column::Todo, None, Some(VersionChoice::Unset));
    assert_eq!(unplanned.planned_version, None);
    let backlog = f.backlog("Backlog");
    assert_eq!(backlog.planned_version, None);

    f.release(Some("v2.0.0"));
    assert_eq!(f.planned(plain.id).as_deref(), Some("v1.0.0"));
}
