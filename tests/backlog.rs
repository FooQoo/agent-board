//! The Backlog: a plan an agent makes is saved there, saving it never moves it, and only
//! sending it to Todo hands it over. Every test uses a temporary data area.

mod common;

#[path = "support/qa.rs"]
mod qa;

use std::path::PathBuf;

use board_core::business::store::model::{AttachmentOwner, NewEpic};
use board_core::business::store::validate::EpicId;
use board_core::business::store::{DraftSave, FileStore};
use board_core::business::tasks::ImageChanges;
use board_core::domain::{
    Actor, Assignee, AttachmentInput, ChangeContext, Column, Draft, NewTask, ProjectId,
};
use chrono::{TimeZone, Utc};
use serde_json::{Value, json};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 21, 0, 0, 0).unwrap()
}

/// The frontmatter every AI card needs before it can leave the Backlog or start.
const CONDITION: &str =
    "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n";

struct Fx {
    _root: tempfile::TempDir,
    shared: PathBuf,
    store: FileStore,
    project: ProjectId,
    dir: PathBuf,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    let store = FileStore::open(&shared);
    let project = store.create_project("Alpha", now()).unwrap().id;
    let dir = shared.join("projects").join(project.as_str());
    Fx {
        _root: root,
        shared,
        store,
        project,
        dir,
    }
}

impl Fx {
    fn plan(&self, title: &str) -> i64 {
        self.store
            .create_task_in_backlog(
                &self.project,
                NewTask {
                    title: title.into(),
                    description: CONDITION.to_owned(),
                    assignee: Assignee::Ai,
                    actor: Actor::Ai,
                    draft: None,
                },
                now(),
            )
            .unwrap()
            .id
    }

    fn human_task(&self, title: &str) -> i64 {
        self.store
            .create_task(
                &self.project,
                NewTask {
                    title: title.into(),
                    description: CONDITION.to_owned(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                now(),
            )
            .unwrap()
            .id
    }

    fn epic(&self, id: &str) -> EpicId {
        self.store
            .create_epic(
                &self.project,
                NewEpic {
                    id: id.into(),
                    name: "Epic".into(),
                    color: None,
                    draft: None,
                    document: None,
                },
                now(),
            )
            .unwrap()
            .id
    }

    fn join(&self, task: i64, epic: &EpicId) {
        self.store
            .set_task_epic(&self.project, task, Some(epic), Actor::Human, now())
            .unwrap();
    }

    /// The send of one card, as the CLI's `mv <id> todo` makes it.
    fn send(
        &self,
        id: i64,
        actor: Actor,
        ack: bool,
    ) -> Result<
        board_core::domain::Changed<board_core::business::store::model::TaskView>,
        board_core::error::CliError,
    > {
        let ctx = ChangeContext {
            actor,
            reason: String::new(),
        };
        if ack {
            self.store
                .move_work_task_confirmed(&self.project, id, Column::Todo, ctx, now())
        } else {
            self.store
                .move_work_task(&self.project, id, Column::Todo, ctx, now())
        }
    }

    fn lane(&self, id: i64) -> Column {
        self.store.task(&self.project, id).unwrap().task_status
    }

    fn task_json(&self, id: i64) -> Value {
        let path = self.dir.join(format!("tasks/{id}/task.json"));
        serde_json::from_str(&task_record::read_to_string(path).unwrap()).unwrap()
    }
}

#[test]
fn a_plan_only_request_is_created_in_the_backlog_and_an_execute_request_in_todo() {
    let f = fx();
    let plan = f.plan("Plan");
    let execute = f.human_task("Execute");
    let task = f.store.task(&f.project, plan).unwrap();
    assert_eq!((task.task_status, task.draft), (Column::Backlog, None));
    assert_eq!(f.lane(execute), Column::Todo);

    // An agent's ordinary `add` is a normal Todo task, as before the Backlog existed.
    let by_agent = f
        .store
        .create_task(
            &f.project,
            NewTask {
                title: "By an agent".into(),
                description: CONDITION.to_owned(),
                assignee: Assignee::Ai,
                actor: Actor::Ai,
                draft: None,
            },
            now(),
        )
        .unwrap();
    assert_eq!((by_agent.task_status, by_agent.draft), (Column::Todo, None));

    // Only a file that uses the Backlog carries formatVersion 2; a card in Todo keeps 1.
    assert_eq!(f.task_json(plan)["formatVersion"], 3);
    assert_eq!(f.task_json(plan)["taskStatus"], "backlog");
    assert_eq!(f.task_json(execute)["formatVersion"], 3);
}

#[test]
fn saving_and_answering_never_move_a_plan_and_it_is_all_there_after_a_restart() {
    let f = fx();
    let id = f.plan("Plan");
    let question = qa::ask(&f.store, &f.project, &[id], "Which way?", &[]);

    // A person edits (the lock), saves, and finalizes: the card stays in the Backlog.
    f.store
        .set_draft(&f.project, id, Some(Draft::Human), false, now())
        .unwrap();
    let saved = f
        .store
        .edit_draft_task_to(
            &f.project,
            id,
            Some("Better plan"),
            Some("## 作業内容\n\nRead this.\n"),
            DraftSave::from_finalize(true),
            now(),
        )
        .unwrap();
    assert_eq!(saved.value.task_status, Column::Backlog);
    assert_eq!(saved.value.draft, None);
    qa::answer(&f.store, &f.project, &question.id, None, Some("Plan A."));
    assert_eq!(f.lane(id), Column::Backlog, "an answer is not a start");

    // A restart reads everything again from the files.
    let reopened = FileStore::open(&f.shared);
    let task = reopened.task(&f.project, id).unwrap();
    assert_eq!(task.task_status, Column::Backlog);
    assert_eq!(task.title, "Better plan");
    assert!(task.description.contains("Read this."));
    assert!(!task.history.is_empty());
    assert_eq!(task.question_ids, vec![question.id.clone()]);
}

#[test]
fn an_agent_can_send_a_plan_but_cannot_confirm_a_warning() {
    let f = fx();
    let first = f.plan("First");
    let second = f.plan("Second");
    let third = f.plan("Third");

    let refused = f.send(first, Actor::Ai, true).unwrap_err();
    assert_eq!(refused.code(), "human_only");
    assert_eq!(f.lane(first), Column::Backlog);

    let by_agent = f.send(third, Actor::Ai, false).unwrap();
    assert!(by_agent.changed);
    assert_eq!(by_agent.value.task_status, Column::Todo);
    assert!(
        by_agent
            .value
            .history
            .last()
            .unwrap()
            .reason
            .contains("An agent")
    );

    let sent = f.send(second, Actor::Human, false).unwrap();
    assert!(sent.changed);
    assert_eq!(sent.value.task_status, Column::Todo);
    assert!(
        sent.value
            .history
            .last()
            .unwrap()
            .reason
            .contains("A person")
    );
    let sent_first = f.send(first, Actor::Human, false).unwrap();
    // Todo is ordered by the send: the second one is last.
    assert!(sent_first.value.position > f.store.task(&f.project, second).unwrap().position);

    // A retry changes nothing.
    let again = f.send(first, Actor::Human, false).unwrap();
    assert!(!again.changed);
}

#[test]
fn an_open_question_is_a_warning_a_person_confirms() {
    let f = fx();
    let id = f.plan("Plan");
    let q = qa::ask(&f.store, &f.project, &[id], "Which way?", &[]);

    let warned = f.send(id, Actor::Human, false).unwrap_err();
    assert_eq!(warned.code(), "send_with_open_questions");
    assert_eq!(f.lane(id), Column::Backlog);

    // The person confirms. The question stays, so the agent cannot run it yet.
    f.send(id, Actor::Human, true).unwrap();
    assert_eq!(f.lane(id), Column::Todo);
    let view = f.store.task(&f.project, id).unwrap();
    assert_eq!(view.open_question_ids, vec![q.id.clone()]);
    // It waits for the answer in Todo, so no agent can run it.
    assert!(view.awaiting_answer);
    assert_eq!(view.agent_status, board_core::domain::RunState::Idle);
}

#[test]
fn a_card_a_person_is_editing_is_not_sent_and_the_edit_is_kept() {
    let f = fx();
    let id = f.plan("Plan");
    f.store
        .set_draft(&f.project, id, Some(Draft::Human), false, now())
        .unwrap();
    for actor in [Actor::Human, Actor::Ai] {
        let refused = f.send(id, actor, false).unwrap_err();
        assert_eq!(refused.code(), "task_is_draft");
    }
    let task = f.store.task(&f.project, id).unwrap();
    assert_eq!(task.task_status, Column::Backlog);
    assert_eq!(task.draft, Some(Draft::Human));
}

/// The CLI's `mv <id> todo` is the send: the same rules, whoever moves.
#[test]
fn mv_from_the_backlog_to_todo_follows_the_rules_of_a_send() {
    let f = fx();
    let ctx = |actor| ChangeContext {
        actor,
        reason: String::new(),
    };

    // An agent sends it like a person does.
    let plan = f.plan("Plan");
    let moved = f
        .store
        .move_work_task(&f.project, plan, Column::Todo, ctx(Actor::Ai), now())
        .unwrap();
    assert!(moved.changed);
    assert_eq!(f.lane(plan), Column::Todo);
    let plan = f.plan("Second plan");
    let moved = f
        .store
        .move_work_task(&f.project, plan, Column::Todo, ctx(Actor::Human), now())
        .unwrap();
    assert!(moved.changed);
    assert_eq!(f.lane(plan), Column::Todo);

    // An open question is refused until the person confirms with --force.
    let asked = f.plan("Asked");
    let q = qa::ask(&f.store, &f.project, &[asked], "Which way?", &[]);
    let warned = f
        .store
        .move_work_task(&f.project, asked, Column::Todo, ctx(Actor::Human), now())
        .unwrap_err();
    assert_eq!(warned.code(), "send_with_open_questions");
    assert_eq!(f.lane(asked), Column::Backlog);
    f.store
        .move_work_task_confirmed(&f.project, asked, Column::Todo, ctx(Actor::Human), now())
        .unwrap();
    assert_eq!(f.lane(asked), Column::Todo);
    assert_eq!(
        f.store.task(&f.project, asked).unwrap().open_question_ids,
        vec![q.id.clone()]
    );

    // A card a person is editing is refused, even for a person.
    let editing = f.plan("Editing");
    f.store
        .set_draft(&f.project, editing, Some(Draft::Human), false, now())
        .unwrap();
    let refused = f
        .store
        .move_work_task_confirmed(&f.project, editing, Column::Todo, ctx(Actor::Human), now())
        .unwrap_err();
    assert_eq!(refused.code(), "task_is_draft");
    assert_eq!(f.lane(editing), Column::Backlog);

    // Doing and Done stay closed to an agent, and a Todo card moves as before.
    let other = f.plan("Other");
    let refused = f
        .store
        .move_work_task(&f.project, other, Column::Doing, ctx(Actor::Ai), now())
        .unwrap_err();
    assert_eq!(refused.code(), "task_in_backlog");
}

#[test]
fn an_epic_is_sent_whole_or_by_chosen_cards_and_a_failure_sends_nothing() {
    let f = fx();
    let epic = f.epic("PLAN");
    let a = f.plan("A");
    let b = f.plan("B");
    let c = f.plan("C");
    for id in [a, b, c] {
        f.join(id, &epic);
    }

    // A person sends the chosen cards only; the rest stay in the Backlog.
    let sent = f
        .store
        .send_epic(
            &f.project,
            &epic,
            Some(&[b]),
            Actor::Human,
            false,
            "",
            now(),
        )
        .unwrap();
    assert_eq!(sent.value.sent, vec![b]);
    assert_eq!(f.lane(a), Column::Backlog);
    assert_eq!(f.lane(b), Column::Todo);

    // A card outside the epic is refused and nothing moves.
    let outside = f.plan("Outside");
    let refused = f
        .store
        .send_epic(
            &f.project,
            &epic,
            Some(&[a, outside]),
            Actor::Human,
            false,
            "",
            now(),
        )
        .unwrap_err();
    assert_eq!(refused.code(), "invalid_value");
    assert_eq!(f.lane(a), Column::Backlog);

    // One card being edited stops the whole send.
    f.store
        .set_draft(&f.project, c, Some(Draft::Human), false, now())
        .unwrap();
    let refused = f
        .store
        .send_epic(&f.project, &epic, None, Actor::Human, false, "", now())
        .unwrap_err();
    assert_eq!(refused.code(), "task_is_draft");
    assert_eq!(f.lane(a), Column::Backlog);
    f.store.set_draft(&f.project, c, None, true, now()).unwrap();

    // An agent cannot confirm a warning when it sends an epic.
    let refused = f
        .store
        .send_epic(&f.project, &epic, None, Actor::Ai, true, "", now())
        .unwrap_err();
    assert_eq!(refused.code(), "human_only");
    assert_eq!(f.lane(a), Column::Backlog);

    // An agent sends every Backlog card that is left, with the user's instruction in the
    // reason. A second send changes nothing.
    let sent = f
        .store
        .send_epic(
            &f.project,
            &epic,
            None,
            Actor::Ai,
            false,
            "The user said to start the plan",
            now(),
        )
        .unwrap();
    assert_eq!(sent.value.sent, vec![a, c]);
    let reason = f
        .store
        .task(&f.project, a)
        .unwrap()
        .history
        .last()
        .unwrap()
        .reason
        .clone();
    assert!(
        reason.contains("An agent sent the task to Todo."),
        "{reason}"
    );
    assert!(
        reason.contains("The user said to start the plan"),
        "{reason}"
    );
    let again = f
        .store
        .send_epic(&f.project, &epic, None, Actor::Human, false, "", now())
        .unwrap();
    assert!(!again.changed);
}

#[test]
fn nothing_leaves_the_backlog_by_a_move_or_a_run_state_except_a_persons_move() {
    let f = fx();
    let id = f.plan("Plan");
    let go = |actor, to| {
        f.store.move_work_task(
            &f.project,
            id,
            to,
            ChangeContext {
                actor,
                reason: "go".into(),
            },
            now(),
        )
    };
    assert_eq!(
        go(Actor::Ai, Column::Doing).unwrap_err().code(),
        "task_in_backlog"
    );
    let state = f.store.set_agent_status(
        &f.project,
        id,
        board_core::domain::RunState::Running,
        ChangeContext {
            actor: Actor::Ai,
            reason: "go".into(),
        },
        now(),
    );
    assert_eq!(state.unwrap_err().code(), "task_in_backlog");
    // An agent may make the send itself, on the user's instruction.
    let other = f.plan("Sent by an agent");
    assert!(
        f.store
            .move_work_task(
                &f.project,
                other,
                Column::Todo,
                ChangeContext {
                    actor: Actor::Ai,
                    reason: "go".into(),
                },
                now(),
            )
            .unwrap()
            .changed
    );
    // A person moves it to Todo (the send), Doing or Done.
    let user_move = |id, to| {
        f.store.move_work_task_for_user(
            &f.project,
            id,
            to,
            ChangeContext {
                actor: Actor::Human,
                reason: "drag".into(),
            },
            now(),
        )
    };
    assert_eq!(f.lane(id), Column::Backlog);
    assert_eq!(
        user_move(id, Column::Todo).unwrap().value.task_status,
        Column::Todo
    );
    let doing = f.plan("To Doing");
    let moved = user_move(doing, Column::Doing).unwrap();
    assert_eq!(moved.value.task_status, Column::Doing);
    assert!(moved.changed);
    assert_eq!(f.lane(doing), Column::Doing);
    let done = f.plan("To Done");
    assert_eq!(
        user_move(done, Column::Done).unwrap().value.task_status,
        Column::Done
    );
}

#[test]
fn an_agent_still_cannot_move_a_backlog_card_to_any_lane() {
    let f = fx();
    let id = f.plan("Plan");
    // Todo is the send, which an agent may make; the other lanes stay closed outright.
    for to in [Column::Doing, Column::Done] {
        let ctx = || ChangeContext {
            actor: Actor::Ai,
            reason: "go".into(),
        };
        let agent = f.store.move_work_task(&f.project, id, to, ctx(), now());
        assert_eq!(agent.unwrap_err().code(), "task_in_backlog");
        let user = f
            .store
            .move_work_task_for_user(&f.project, id, to, ctx(), now());
        assert_eq!(user.unwrap_err().code(), "task_in_backlog");
    }
    assert_eq!(f.lane(id), Column::Backlog);
}

#[test]
fn a_persons_move_to_doing_or_done_follows_the_rules_of_a_send() {
    let f = fx();
    let ctx = || ChangeContext {
        actor: Actor::Human,
        reason: "drag".into(),
    };
    let id = f.plan("Plan");
    let q = qa::ask(&f.store, &f.project, &[id], "Which way?", &[]);
    let from = Column::Backlog;

    // An open question is confirmed first, as for a send; nothing moved.
    let warned = f
        .store
        .move_work_task_for_user_from(&f.project, id, from, Column::Doing, ctx(), now())
        .unwrap_err();
    assert_eq!(warned.code(), "send_with_open_questions");
    assert_eq!(f.lane(id), Column::Backlog);

    // The confirmed move goes through and the question stays.
    f.store
        .move_work_task_for_user_confirmed(&f.project, id, from, Column::Doing, ctx(), now())
        .unwrap();
    let view = f.store.task(&f.project, id).unwrap();
    assert_eq!(view.task_status, Column::Doing);
    assert_eq!(view.open_question_ids, vec![q.id]);

    // A card a person is editing is not moved.
    let editing = f.plan("Editing");
    f.store
        .set_draft(&f.project, editing, Some(Draft::Human), false, now())
        .unwrap();
    for to in [Column::Doing, Column::Done] {
        let refused = f
            .store
            .move_work_task_for_user(&f.project, editing, to, ctx(), now())
            .unwrap_err();
        assert_eq!(refused.code(), "task_is_draft");
    }
    assert_eq!(f.lane(editing), Column::Backlog);
}

#[test]
fn only_a_person_takes_an_unstarted_todo_card_back_to_the_backlog() {
    let f = fx();
    let id = f.human_task("Todo card");
    let back = |actor| {
        f.store.move_work_task(
            &f.project,
            id,
            Column::Backlog,
            ChangeContext {
                actor,
                reason: "back".into(),
            },
            now(),
        )
    };
    assert_eq!(back(Actor::Ai).unwrap_err().code(), "human_only");
    let moved = back(Actor::Human).unwrap();
    assert_eq!(moved.value.task_status, Column::Backlog);
    // An agent can send it again, on the user's instruction.
    assert!(f.send(id, Actor::Ai, false).unwrap().changed);

    // A started card cannot go back.
    let started = f.human_task("Started");
    f.store
        .move_work_task(
            &f.project,
            started,
            Column::Doing,
            ChangeContext {
                actor: Actor::Ai,
                reason: "go".into(),
            },
            now(),
        )
        .unwrap();
    let refused = f.store.move_work_task_for_user(
        &f.project,
        started,
        Column::Backlog,
        ChangeContext {
            actor: Actor::Human,
            reason: "back".into(),
        },
        now(),
    );
    assert!(refused.is_err());
    assert_eq!(f.lane(started), Column::Doing);
}

#[test]
fn the_agent_surfaces_ignore_the_backlog() {
    let f = fx();
    let plan = f.plan("Plan");
    let ready = f.human_task("Ready");
    let snapshot = f.store.board(&f.project).unwrap();
    let table = board_core::business::progress::build(&snapshot, &f.shared, now());
    let next: Vec<i64> = table.next_tasks.iter().map(|t| t.id).collect();
    assert_eq!(
        next,
        vec![ready],
        "a plan is no candidate before it is sent"
    );
    let listed: Vec<i64> = table
        .epics
        .iter()
        .flat_map(|e| e.tasks.iter().map(|t| t.id))
        .chain(table.unassigned.iter().map(|t| t.id))
        .collect();
    assert!(!listed.contains(&plan));
    // After the send it is a candidate like any Todo card.
    f.send(plan, Actor::Human, false).unwrap();
    let snapshot = f.store.board(&f.project).unwrap();
    let table = board_core::business::progress::build(&snapshot, &f.shared, now());
    let next: Vec<i64> = table.next_tasks.iter().map(|t| t.id).collect();
    assert!(next.contains(&plan));
}

#[test]
fn an_epic_waits_for_a_plan_that_is_still_in_the_backlog() {
    let f = fx();
    let epic = f.epic("WAVES");
    let first = f.plan("First");
    let second = f.human_task("Second");
    f.join(first, &epic);
    f.join(second, &epic);
    f.store
        .update_epic(
            &f.project,
            &epic,
            board_core::business::store::model::EpicUpdate {
                document: Some("---\nwaves:\n- 1\n- 2\n---\n\n## 目的\n\nx\n".to_string()),
                ..Default::default()
            },
            now(),
        )
        .unwrap();
    let snapshot = f.store.board(&f.project).unwrap();
    let table = board_core::business::progress::build(&snapshot, &f.shared, now());
    assert!(
        table.next_tasks.iter().all(|t| t.id != second),
        "wave 2 waits while wave 1 is in the Backlog"
    );
}

/// A file holding `draft: "ai"` is invalid: the board reports it, keeps the other
/// work, and never rewrites the file.
#[test]
fn a_file_with_the_old_ai_draft_is_reported_invalid_and_left_unchanged() {
    let f = fx();
    let old = f.human_task("Old plan");
    let kept = f.human_task("Kept");
    let path = f.dir.join(format!("tasks/{old}/task.json"));
    let mut json: Value =
        serde_json::from_str(&task_record::read_to_string(&path).unwrap()).unwrap();
    json["draft"] = json!("ai");
    task_record::write(&path, serde_json::to_string_pretty(&json).unwrap()).unwrap();
    let before = task_record::read(&path).unwrap();

    let board = f.store.board(&f.project).unwrap();
    assert!(board.tasks.iter().all(|t| t.id != old));
    assert!(board.tasks.iter().any(|t| t.id == kept));
    assert!(
        board
            .problems
            .iter()
            .any(|p| p.file.contains(&format!("tasks/{old}/task.json"))),
        "{:?}",
        board.problems
    );
    assert!(f.store.task(&f.project, old).is_err());
    // A write elsewhere does not touch it, and there is no marker or conversion.
    f.store
        .add_history(&f.project, kept, Some("note"), now())
        .unwrap();
    assert_eq!(task_record::read(&path).unwrap(), before);
    assert!(!f.dir.join(".internal/backlog-migrated").exists());

    let epic = f.epic("OLD");
    let epic_path = f.dir.join("epics/OLD/epic.json");
    let mut stored: Value =
        serde_json::from_str(&task_record::read_to_string(&epic_path).unwrap()).unwrap();
    stored["draft"] = json!("ai");
    task_record::write(&epic_path, serde_json::to_string_pretty(&stored).unwrap()).unwrap();
    assert!(f.store.epic(&f.project, &epic).is_err());
}

#[test]
fn a_newer_file_format_is_left_out_like_any_other_unsupported_version() {
    let f = fx();
    let id = f.plan("Plan");
    let path = f.dir.join(format!("tasks/{id}/task.json"));
    let mut json: Value =
        serde_json::from_str(&task_record::read_to_string(&path).unwrap()).unwrap();
    json["formatVersion"] = json!(4);
    task_record::write(&path, serde_json::to_string_pretty(&json).unwrap()).unwrap();
    let board = f.store.board(&f.project).unwrap();
    assert!(board.tasks.is_empty());
    assert!(board.problems.iter().any(|p| p.field == "formatVersion"));
}

fn png() -> Vec<u8> {
    vec![
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6,
        0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240,
        31, 0, 5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ]
}

const IMAGE_ID: &str = "00000000000000000000000000000001";

/// A task with one image, left as a person's draft.
fn draft_with_image(f: &Fx) -> (i64, AttachmentOwner) {
    let id = f.human_task("Card");
    let owner = AttachmentOwner::Task(id);
    f.store
        .set_draft(&f.project, id, Some(Draft::Human), false, now())
        .unwrap();
    f.store
        .add_attachment_for_user(
            &f.project,
            &owner,
            AttachmentInput {
                id: IMAGE_ID.into(),
                name: "a.png".into(),
                bytes: png(),
            },
            now(),
        )
        .unwrap();
    (id, owner)
}

fn removing_the_image() -> ImageChanges {
    ImageChanges {
        removed: vec![IMAGE_ID.into()],
        added: Vec::new(),
    }
}

#[test]
fn a_save_refused_as_not_a_draft_keeps_the_images() {
    let f = fx();
    let (id, owner) = draft_with_image(&f);
    f.store
        .set_draft(&f.project, id, None, false, now())
        .unwrap();
    let refused = f
        .store
        .edit_draft_task_with_images(
            &f.project,
            id,
            (None, None),
            DraftSave::default(),
            removing_the_image(),
            now(),
        )
        .unwrap_err();
    assert_eq!(refused.code(), "task_not_draft");
    f.store
        .attachment_path(&f.project, &owner, IMAGE_ID)
        .unwrap();
}

#[test]
fn a_draft_save_removes_the_images_and_saves_the_text_together() {
    let f = fx();
    let (id, owner) = draft_with_image(&f);
    let saved = f
        .store
        .edit_draft_task_with_images(
            &f.project,
            id,
            (None, Some("new text")),
            DraftSave::default(),
            removing_the_image(),
            now(),
        )
        .unwrap();
    assert!(saved.changed);
    assert_eq!(
        f.store
            .attachment_path(&f.project, &owner, IMAGE_ID)
            .unwrap_err()
            .code(),
        "attachment_not_found"
    );
}

const OTHER_ID: &str = "00000000000000000000000000000002";
const THIRD_ID: &str = "00000000000000000000000000000003";

fn new_image(id: &str) -> AttachmentInput {
    AttachmentInput {
        id: id.into(),
        name: "b.png".into(),
        bytes: png(),
    }
}

#[test]
fn a_save_whose_addition_collides_keeps_every_image_and_the_text() {
    let f = fx();
    let (id, owner) = draft_with_image(&f);
    f.store
        .add_attachment_for_user(&f.project, &owner, new_image(OTHER_ID), now())
        .unwrap();
    let before = f.store.task(&f.project, id).unwrap().description;
    let refused = f
        .store
        .edit_draft_task_with_images(
            &f.project,
            id,
            (None, Some("new text")),
            DraftSave::default(),
            ImageChanges {
                removed: vec![IMAGE_ID.into()],
                added: vec![new_image(OTHER_ID)],
            },
            now(),
        )
        .unwrap_err();
    assert_eq!(refused.code(), "invalid_value");
    for kept in [IMAGE_ID, OTHER_ID] {
        f.store.attachment_path(&f.project, &owner, kept).unwrap();
    }
    assert_eq!(f.store.task(&f.project, id).unwrap().description, before);
}

#[test]
fn a_save_that_reuses_a_removed_id_is_refused_and_keeps_the_image() {
    let f = fx();
    let (id, owner) = draft_with_image(&f);
    let refused = f
        .store
        .edit_draft_task_with_images(
            &f.project,
            id,
            (None, None),
            DraftSave::default(),
            ImageChanges {
                removed: vec![IMAGE_ID.into()],
                added: vec![new_image(IMAGE_ID)],
            },
            now(),
        )
        .unwrap_err();
    assert_eq!(refused.code(), "invalid_value");
    f.store
        .attachment_path(&f.project, &owner, IMAGE_ID)
        .unwrap();
}

#[test]
fn a_draft_save_swaps_images_and_saves_the_text() {
    let f = fx();
    let (id, owner) = draft_with_image(&f);
    let saved = f
        .store
        .edit_draft_task_with_images(
            &f.project,
            id,
            (None, Some("new text")),
            DraftSave::default(),
            ImageChanges {
                removed: vec![IMAGE_ID.into()],
                added: vec![new_image(THIRD_ID)],
            },
            now(),
        )
        .unwrap();
    assert!(saved.changed);
    assert!(saved.value.description.contains("new text"));
    f.store
        .attachment_path(&f.project, &owner, THIRD_ID)
        .unwrap();
    assert_eq!(
        f.store
            .attachment_path(&f.project, &owner, IMAGE_ID)
            .unwrap_err()
            .code(),
        "attachment_not_found"
    );
}

#[path = "support/task_record.rs"]
mod task_record;
