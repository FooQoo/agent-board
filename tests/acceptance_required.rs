//! An AI card needs an acceptance condition before it leaves the Backlog or starts, and gets a
//! default final result plan when it has none. A person's card needs neither.

use board_core::business::store::FileStore;
use board_core::business::store::model::NewEpic;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use board_core::error::CliError;
use chrono::{TimeZone, Utc};

const WITH_CONDITION: &str =
    "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\nBody\n";
const WITH_PLANS: &str = "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\nresultPlans:\n  - id: RP-1\n    content: The first look\n    condition: When it runs\n  - id: RP-2\n    content: The result\n    condition: When done\n    final: true\n---\n\nBody\n";
const MIDDLE_PLAN_ONLY: &str = "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\nresultPlans:\n  - id: RP-1\n    content: The first look\n    condition: When it runs\n---\n\nBody\n";

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap()
}

struct Fx {
    _root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Alpha", now()).unwrap().id;
    Fx {
        _root: root,
        store,
        project,
    }
}

fn new(title: &str, description: &str, assignee: Assignee) -> NewTask {
    NewTask {
        title: title.into(),
        description: description.into(),
        assignee,
        actor: Actor::Human,
        draft: None,
    }
}

fn ctx() -> ChangeContext {
    ChangeContext {
        actor: Actor::Human,
        reason: "Go.".into(),
    }
}

impl Fx {
    fn backlog(&self, description: &str, assignee: Assignee) -> i64 {
        self.store
            .create_task_in_backlog(&self.project, new("Card", description, assignee), now())
            .unwrap()
            .id
    }
}

#[test]
fn an_ai_card_without_a_condition_cannot_be_sent_or_moved_or_created_in_todo() {
    let f = fx();
    let id = f.backlog("", Assignee::Ai);
    let sent = f.store.move_work_task(
        &f.project,
        id,
        board_core::domain::Column::Todo,
        board_core::domain::ChangeContext {
            actor: Actor::Human,
            reason: String::new(),
        },
        now(),
    );
    assert!(
        matches!(sent, Err(CliError::AcceptanceRequired { id: n }) if n == id),
        "{sent:?}"
    );
    let moved = f
        .store
        .move_work_task_for_user(&f.project, id, Column::Doing, ctx(), now());
    assert!(
        matches!(moved, Err(CliError::AcceptanceRequired { .. })),
        "{moved:?}"
    );
    assert_eq!(
        f.store.task(&f.project, id).unwrap().task_status,
        Column::Backlog
    );
    let created = f
        .store
        .create_task(&f.project, new("Direct", "", Assignee::Ai), now());
    assert!(
        matches!(created, Err(CliError::AcceptanceRequired { .. })),
        "{created:?}"
    );
    assert_eq!(created.unwrap_err().code(), "acceptance_required");
}

#[test]
fn the_backlog_saves_and_edits_a_card_without_conditions() {
    let f = fx();
    let id = f.backlog("", Assignee::Ai);
    let edited = f
        .store
        .edit_task(&f.project, id, Some("Renamed"), None, now());
    assert!(edited.is_ok(), "{edited:?}");
}

#[test]
fn a_person_card_needs_no_condition() {
    let f = fx();
    let id = f.backlog("", Assignee::Human);
    f.store
        .move_work_task(
            &f.project,
            id,
            board_core::domain::Column::Todo,
            board_core::domain::ChangeContext {
                actor: Actor::Human,
                reason: String::new(),
            },
            now(),
        )
        .unwrap();
    let direct = f
        .store
        .create_task(&f.project, new("Mine", "", Assignee::Human), now());
    assert!(direct.is_ok(), "{direct:?}");
    let view = f.store.task(&f.project, id).unwrap();
    assert!(view.result_plans.is_empty());
}

#[test]
fn a_send_fills_the_default_final_plan_and_never_a_condition() {
    let f = fx();
    let id = f.backlog(WITH_CONDITION, Assignee::Ai);
    assert!(
        f.store
            .task(&f.project, id)
            .unwrap()
            .result_plans
            .is_empty()
    );
    f.store
        .move_work_task(
            &f.project,
            id,
            board_core::domain::Column::Todo,
            board_core::domain::ChangeContext {
                actor: Actor::Human,
                reason: String::new(),
            },
            now(),
        )
        .unwrap();
    let view = f.store.task(&f.project, id).unwrap();
    assert_eq!(view.task_status, Column::Todo);
    assert_eq!(view.acceptance.len(), 1);
    assert_eq!(view.result_plans.len(), 1);
    let plan = &view.result_plans[0].plan;
    assert!(plan.is_final);
    assert_eq!(plan.id, "RP-1");
    assert_eq!(plan.content, "A report of what was made (1 to 3 lines)");
}

#[test]
fn the_default_plan_follows_the_language_of_the_card() {
    let f = fx();
    let id = f.backlog(
        "---\nacceptance:\n  - id: AC-1\n    text: 動く。\n    done: false\n---\n\n日本語の本文\n",
        Assignee::Ai,
    );
    f.store
        .move_work_task(
            &f.project,
            id,
            board_core::domain::Column::Todo,
            board_core::domain::ChangeContext {
                actor: Actor::Human,
                reason: String::new(),
            },
            now(),
        )
        .unwrap();
    let plan = &f.store.task(&f.project, id).unwrap().result_plans[0].plan;
    assert_eq!(plan.content, "何ができたかの報告(1〜3 行)");
}

#[test]
fn an_existing_final_plan_is_left_alone_and_a_middle_plan_keeps_its_number() {
    let f = fx();
    let kept = f.backlog(WITH_PLANS, Assignee::Ai);
    let middle = f.backlog(MIDDLE_PLAN_ONLY, Assignee::Ai);
    f.store
        .move_work_task(
            &f.project,
            kept,
            board_core::domain::Column::Todo,
            board_core::domain::ChangeContext {
                actor: Actor::Human,
                reason: String::new(),
            },
            now(),
        )
        .unwrap();
    f.store
        .move_work_task(
            &f.project,
            middle,
            board_core::domain::Column::Todo,
            board_core::domain::ChangeContext {
                actor: Actor::Human,
                reason: String::new(),
            },
            now(),
        )
        .unwrap();
    let kept = f.store.task(&f.project, kept).unwrap();
    assert_eq!(kept.result_plans.len(), 2);
    let middle = f.store.task(&f.project, middle).unwrap();
    let ids: Vec<_> = middle
        .result_plans
        .iter()
        .map(|p| (p.plan.id.as_str(), p.plan.is_final))
        .collect();
    assert_eq!(ids, [("RP-1", false), ("RP-2", true)]);
}

#[test]
fn an_epic_send_is_refused_whole_when_one_card_has_no_condition() {
    let f = fx();
    let epic = f
        .store
        .create_epic(
            &f.project,
            NewEpic {
                id: "E".into(),
                name: "Epic".into(),
                color: None,
                draft: None,
                document: None,
            },
            now(),
        )
        .unwrap()
        .id;
    let ready = f.backlog(WITH_CONDITION, Assignee::Ai);
    let bare = f.backlog("", Assignee::Ai);
    for id in [ready, bare] {
        f.store
            .set_task_epic(&f.project, id, Some(&epic), Actor::Human, now())
            .unwrap();
    }
    let sent = f
        .store
        .send_epic(&f.project, &epic, None, Actor::Human, false, "", now());
    assert!(
        matches!(sent, Err(CliError::AcceptanceRequired { id }) if id == bare),
        "{sent:?}"
    );
    for id in [ready, bare] {
        assert_eq!(
            f.store.task(&f.project, id).unwrap().task_status,
            Column::Backlog
        );
    }
}
