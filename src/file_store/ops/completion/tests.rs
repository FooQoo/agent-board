use std::path::PathBuf;

use chrono::{TimeZone, Utc};

use crate::domain::{
    Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, ResultKind, RunState,
};
use crate::file_store::{FileStore, ResultInput};

pub(super) fn at(day: u32) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, day, 0, 0, 0).unwrap()
}

pub(super) const OPEN: &str = "---\nacceptance:\n  - id: AC-1\n    text: First\n    done: true\n  - id: AC-2\n    text: Second\n    done: false\n---\n\nWork.\n";
pub(super) const COMPLETE: &str = "---\nacceptance:\n  - id: AC-1\n    text: First\n    done: true\n  - id: AC-2\n    text: Second\n    done: true\n---\n\nWork.\n";

/// A result as `rap result add` records it: no title, link, image, key, or publication.
pub(super) fn result_input(kind: ResultKind, plan: Option<&str>, summary: &str) -> ResultInput {
    ResultInput {
        kind,
        title: None,
        summary: summary.into(),
        link: None,
        images: Vec::new(),
        key: None,
        published: None,
        plan: plan.map(str::to_owned),
    }
}

pub(super) struct Fixture {
    _root: tempfile::TempDir,
    pub(super) store: FileStore,
    pub(super) project: ProjectId,
}

impl Fixture {
    pub(super) fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let store = FileStore::open(&root.path().join("shared"));
        let project = store.create_project("Alpha", at(1)).unwrap().id;
        Self {
            _root: root,
            store,
            project,
        }
    }

    fn task(&self, name: &str, assignee: Assignee, body: &str, draft: bool) -> i64 {
        self.store
            .create_task(
                &self.project,
                NewTask {
                    title: name.into(),
                    description: body.into(),
                    assignee,
                    actor: Actor::Human,
                    draft: draft.then_some(crate::domain::Draft::Human),
                },
                at(1),
            )
            .unwrap()
            .id
    }

    fn ai_draft(&self, name: &str, body: &str) -> i64 {
        self.store
            .create_task_in_backlog(
                &self.project,
                NewTask {
                    title: name.into(),
                    description: body.into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Ai,
                    draft: None,
                },
                at(1),
            )
            .unwrap()
            .id
    }

    /// Record a final result without a plan, as `rap result add <id> --final` does.
    pub(super) fn try_final_result(
        &self,
        id: i64,
        when: chrono::DateTime<Utc>,
    ) -> Result<(), crate::error::CliError> {
        self.store
            .add_result(
                &self.project,
                id,
                result_input(ResultKind::Final, None, "The work is finished."),
                when,
            )
            .map(drop)
    }

    /// Record a final result on a card whose conditions may still be open. The final-result gate
    /// holds such a result, so check every condition for the moment of recording and reopen the
    /// ones that were open afterwards: the card ends up with a final result and its original
    /// conditions, as it would after a person unchecked a condition.
    pub(super) fn final_result(&self, id: i64, when: chrono::DateTime<Utc>) {
        let path = self.path(id);
        let before = std::fs::read_to_string(&path).unwrap();
        let open: Vec<usize> = before
            .lines()
            .enumerate()
            .filter(|(_, line)| line.trim() == "done: false")
            .map(|(index, _)| index)
            .collect();
        if open.is_empty() {
            self.try_final_result(id, when).unwrap();
            return;
        }
        std::fs::write(&path, before.replace("done: false", "done: true")).unwrap();
        self.try_final_result(id, when).unwrap();
        let after = std::fs::read_to_string(&path).unwrap();
        let reopened: Vec<String> = after
            .lines()
            .enumerate()
            .map(|(index, line)| {
                if open.contains(&index) {
                    line.replace("done: true", "done: false")
                } else {
                    line.to_owned()
                }
            })
            .collect();
        std::fs::write(&path, reopened.join("\n") + "\n").unwrap();
    }

    fn path(&self, id: i64) -> PathBuf {
        self.store
            .shared_dir()
            .join("projects")
            .join(self.project.as_str())
            .join("tasks")
            .join(id.to_string())
            .join("TASK.md")
    }

    pub(super) fn replace_description(&self, id: i64, description: &str) {
        let path = self.path(id);
        let current = std::fs::read_to_string(&path).unwrap();
        let stored = super::super::super::history::parse_task(
            &current,
            super::super::super::history::ParseMode::Stored,
        );
        let input = super::super::super::history::parse_task(
            description,
            super::super::super::history::ParseMode::NewInput,
        );
        let next = super::super::super::history::compose_task(
            description,
            &input.body,
            Some(&input.acceptance),
            &stored.history,
        )
        .unwrap();
        std::fs::write(path, next).unwrap();
    }
}

#[test]
fn automatic_completion_uses_the_body_language() {
    let f = Fixture::new();
    let id = f.task(
        "Japanese",
        Assignee::Ai,
        &format!("{COMPLETE}\n日本語の本文。"),
        false,
    );
    f.final_result(id, at(1));
    assert!(f.store.auto_complete_all(at(2)).unwrap());
    assert_eq!(
        f.store
            .task(&f.project, id)
            .unwrap()
            .history
            .last()
            .unwrap()
            .reason,
        "最終の成果を記録し、予約した成果がすべて届きました。"
    );
}

#[test]
fn completed_ai_todo_moves_once_and_records_a_reasoned_lane_event() {
    let f = Fixture::new();
    let id = f.task("Complete", Assignee::Ai, COMPLETE, false);
    f.final_result(id, at(1));

    assert!(f.store.auto_complete_all(at(2)).unwrap());
    assert!(!f.store.auto_complete_all(at(3)).unwrap());

    let task = f.store.task(&f.project, id).unwrap();
    assert_eq!(task.task_status, Column::Done);
    assert_eq!(task.agent_status, RunState::Idle);
    let completed: Vec<_> = task
        .history
        .iter()
        .filter(|e| e.reason == super::AUTO_DONE_REASON)
        .collect();
    assert_eq!(completed.len(), 1);
    assert!(!completed[0].reason.is_empty());
}

#[test]
fn only_valid_fully_done_ai_cards_with_a_final_result_are_eligible() {
    let f = Fixture::new();
    let open = f.task("Open", Assignee::Ai, OPEN, false);
    let human = f.task("Human", Assignee::Human, COMPLETE, false);
    let draft = f.task("Draft", Assignee::Ai, COMPLETE, true);
    let ai_draft = f.ai_draft("AI draft", COMPLETE);
    // A card that is not an AI card in Todo or Doing may refuse a result; the card must stay
    // where it is whether or not the result was recorded.
    for id in [human, draft, ai_draft] {
        let _ = f.try_final_result(id, at(1));
    }
    f.final_result(open, at(1));
    // A card with no condition cannot be created in Todo, so empty its conditions in the file.
    // It is still eligible: it needs only its final result.
    let none = f.task("None", Assignee::Ai, COMPLETE, false);
    f.final_result(none, at(1));
    let stored = std::fs::read_to_string(f.path(none)).unwrap();
    let (_, history) = stored.split_once("history:").unwrap();
    std::fs::write(
        f.path(none),
        format!("---\nacceptance: []\nhistory:{history}"),
    )
    .unwrap();
    let invalid = f.task("Invalid", Assignee::Ai, OPEN, false);
    f.final_result(invalid, at(1));
    let valid = std::fs::read_to_string(f.path(invalid)).unwrap();
    let (_, history) = valid.split_once("history:").unwrap();
    std::fs::write(
        f.path(invalid),
        format!("---\nacceptance: nope\nhistory:{history}"),
    )
    .unwrap();

    f.store.auto_complete_all(at(2)).unwrap();

    for id in [open, human, draft, ai_draft, invalid] {
        assert_ne!(
            f.store.task(&f.project, id).unwrap().task_status,
            Column::Done
        );
    }
    assert_eq!(
        f.store.task(&f.project, none).unwrap().task_status,
        Column::Done
    );
}

#[test]
fn pending_is_left_alone_then_answered_task_is_reconsidered() {
    let f = Fixture::new();
    let id = f.task("Pending", Assignee::Ai, COMPLETE, false);
    f.store
        .move_work_task(
            &f.project,
            id,
            Column::Doing,
            ChangeContext {
                actor: Actor::Ai,
                reason: "Start".into(),
            },
            at(2),
        )
        .unwrap();
    f.final_result(id, at(2));
    f.store
        .ask_questions(
            &f.project,
            crate::file_store::AskInput {
                held: false,
                urgent: None,
                kind: crate::file_store::qa::QuestionKind::Decision,
                actor: Actor::Ai,
                brainstorm: None,
                questions: vec![crate::file_store::AskQuestion {
                    body: "Question".into(),
                    choices: vec![
                        crate::file_store::model::Choice {
                            id: "a".into(),
                            label: "A".into(),
                        },
                        crate::file_store::model::Choice {
                            id: "b".into(),
                            label: "B".into(),
                        },
                    ],
                    recommended_choice_id: None,
                    tasks: Vec::new(),
                    images: Vec::new(),
                }],
                tasks: vec![id],
            },
            at(3),
        )
        .unwrap();

    f.store.auto_complete_all(at(4)).unwrap();
    let waiting = f.store.task(&f.project, id).unwrap();
    assert!(waiting.awaiting_answer);
    assert_eq!(waiting.agent_status, RunState::Idle);
    f.store
        .answer_questions(
            &f.project,
            vec![crate::file_store::AnswerItem {
                question_id: "Q-1".into(),
                choice_id: Some("a".into()),
                text: None,
                images: Vec::new(),
            }],
            crate::file_store::qa::AnswerVia::Ui,
            at(5),
        )
        .unwrap();
    f.store.auto_complete_all(at(6)).unwrap();

    let task = f.store.task(&f.project, id).unwrap();
    assert_eq!(task.task_status, Column::Done);
    assert_eq!(task.agent_status, RunState::Idle);
}

mod external_edit;
mod results;
