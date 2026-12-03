//! A final result of an AI card with unmet acceptance conditions is held: nothing is saved as a
//! result, a question with three choices is filed for the person, and the agent gets
//! `final_result_held`. The person's answer removes the conditions and records the result,
//! lets the agent continue, or stops the run.

use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, ResultKind};
use board_core::error::CliError;
use board_core::file_store::qa::{AnswerVia, QuestionStatus};
use board_core::file_store::{AnswerItem, FileStore, ResultInput};
use chrono::{DateTime, TimeZone, Utc};

const TWO_CONDITIONS: &str = "---\nacceptance:\n  - id: AC-1\n    text: First\n    done: false\n  - id: AC-2\n    text: Second\n    done: false\n---\n\nBody\n";

fn now() -> DateTime<Utc> {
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
    let project = store.create_project("Gate", now()).unwrap().id;
    Fx {
        _root: root,
        store,
        project,
    }
}

fn final_input(summary: &str) -> ResultInput {
    ResultInput {
        kind: ResultKind::Final,
        title: None,
        summary: summary.into(),
        link: None,
        images: Vec::new(),
        key: None,
        published: None,
        plan: None,
    }
}

impl Fx {
    fn card(&self, assignee: Assignee) -> i64 {
        self.store
            .create_task(
                &self.project,
                NewTask {
                    title: "Card".into(),
                    description: TWO_CONDITIONS.into(),
                    assignee,
                    actor: Actor::Human,
                    draft: None,
                },
                now(),
            )
            .unwrap()
            .id
    }

    fn check(&self, id: i64, condition: &str) {
        self.store
            .set_acceptance_done(&self.project, id, condition, true, now())
            .unwrap();
    }

    fn hold(&self, id: i64) -> (String, Vec<String>) {
        let error = self
            .store
            .add_result(&self.project, id, final_input("All done."), now())
            .unwrap_err();
        match error {
            CliError::FinalResultHeld {
                id: card,
                question_id,
                unmet,
            } => {
                assert_eq!(card, id);
                (question_id, unmet)
            }
            other => panic!("expected final_result_held, got {other:?}"),
        }
    }

    fn answer(&self, question: &str, choice: Option<&str>, text: Option<&str>) {
        self.store
            .answer_questions(
                &self.project,
                vec![AnswerItem {
                    question_id: question.into(),
                    choice_id: choice.map(str::to_owned),
                    text: text.map(str::to_owned),
                    images: Vec::new(),
                }],
                AnswerVia::Ui,
                now(),
            )
            .unwrap();
    }

    fn history(&self, id: i64) -> Vec<String> {
        self.store
            .task(&self.project, id)
            .unwrap()
            .history
            .into_iter()
            .map(|h| h.reason)
            .collect()
    }
}

fn lines_with(history: &[String], needle: &str) -> usize {
    history.iter().filter(|line| line.contains(needle)).count()
}

#[test]
fn a_final_result_with_unmet_conditions_is_held_and_a_question_is_filed() {
    let f = fx();
    let id = f.card(Assignee::Ai);
    f.check(id, "AC-1");
    let error = f
        .store
        .add_result(&f.project, id, final_input("All done."), now())
        .unwrap_err();
    assert_eq!(error.code(), "final_result_held");
    assert_eq!(error.exit_code(), 1);
    assert!(error.message().contains("AC-2"), "{}", error.message());
    assert!(error.message().contains("Q-1"), "{}", error.message());
    assert!(
        error.reason().contains("agboard message wait Q-1"),
        "{}",
        error.reason()
    );

    let view = f.store.task(&f.project, id).unwrap();
    assert!(view.results.is_empty());
    assert_eq!(view.question_ids, vec!["Q-1".to_string()]);
    let questions = f.store.questions(&f.project).unwrap();
    assert_eq!(questions.len(), 1);
    let question = &questions[0];
    assert_eq!(question.id, "Q-1");
    assert_eq!(question.tasks, vec![id]);
    assert_eq!(question.status, QuestionStatus::Open);
    let choices: Vec<&str> = question.choices.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(choices, ["remove", "continue", "stop", "other"]);
    assert!(
        question.body.contains("- AC-2: Second"),
        "{}",
        question.body
    );
    assert!(!question.body.contains("AC-1"), "{}", question.body);
}

#[test]
fn a_retry_while_the_question_is_open_returns_the_same_error_without_a_second_question() {
    let f = fx();
    let id = f.card(Assignee::Ai);
    let (first, unmet) = f.hold(id);
    assert_eq!(unmet, ["AC-1", "AC-2"]);
    let (second, _) = f.hold(id);
    assert_eq!(first, second);
    assert_eq!(f.store.questions(&f.project).unwrap().len(), 1);
}

#[test]
fn removing_the_unmet_conditions_records_the_held_result() {
    let f = fx();
    let id = f.card(Assignee::Ai);
    f.check(id, "AC-1");
    let (question, _) = f.hold(id);
    f.answer(&question, Some("remove"), None);

    let view = f.store.task(&f.project, id).unwrap();
    let kept: Vec<&str> = view.acceptance.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(kept, ["AC-1"]);
    assert!(view.acceptance.iter().all(|c| c.done));
    assert_eq!(view.results.len(), 1);
    assert_eq!(view.results[0].kind, ResultKind::Final);
    assert_eq!(view.results[0].summary, "All done.");
    let history = f.history(id);
    assert_eq!(lines_with(&history, "Recorded final result"), 1);
    assert_eq!(
        lines_with(&history, "removed the unmet conditions (AC-2)"),
        1
    );
    assert_eq!(lines_with(&history, "Answered a question"), 1);
}

#[test]
fn continuing_discards_the_held_result_and_a_new_attempt_checks_again() {
    let f = fx();
    let id = f.card(Assignee::Ai);
    let (question, _) = f.hold(id);
    f.answer(&question, Some("continue"), None);

    let view = f.store.task(&f.project, id).unwrap();
    assert!(view.results.is_empty());
    assert_eq!(view.acceptance.len(), 2);
    let history = f.history(id);
    assert_eq!(lines_with(&history, "asked the agent to keep working"), 1);
    assert_eq!(lines_with(&history, "Recorded final result"), 0);

    let (again, _) = f.hold(id);
    assert_ne!(again, question);
}

#[test]
fn other_with_a_note_keeps_the_agent_working_and_the_note_is_in_the_history() {
    let f = fx();
    let id = f.card(Assignee::Ai);
    let (question, _) = f.hold(id);
    f.answer(
        &question,
        Some("other"),
        Some("Please finish the second one."),
    );
    assert!(f.store.task(&f.project, id).unwrap().results.is_empty());
    let history = f.history(id);
    assert_eq!(lines_with(&history, "asked the agent to keep working"), 1);
    assert_eq!(lines_with(&history, "Please finish the second one."), 1);
}

#[test]
fn stopping_discards_the_held_result_and_logs_one_line() {
    let f = fx();
    let id = f.card(Assignee::Ai);
    let (question, _) = f.hold(id);
    f.answer(&question, Some("stop"), None);

    let view = f.store.task(&f.project, id).unwrap();
    assert!(view.results.is_empty());
    assert_eq!(view.acceptance.len(), 2);
    assert_eq!(lines_with(&f.history(id), "stopped the run"), 1);
    let (again, _) = f.hold(id);
    assert_ne!(again, question);
}

#[test]
fn a_held_result_is_found_by_the_stop_check_before_the_answer() {
    let f = fx();
    let id = f.card(Assignee::Ai);
    let (question, _) = f.hold(id);
    let item = |choice: &str| AnswerItem {
        question_id: question.clone(),
        choice_id: Some(choice.into()),
        text: None,
        images: Vec::new(),
    };
    assert_eq!(f.store.held_final_stops(&f.project, &[item("stop")]), [id]);
    assert!(
        f.store
            .held_final_stops(&f.project, &[item("continue")])
            .is_empty()
    );
}

#[test]
fn a_final_result_with_every_condition_met_is_recorded_normally() {
    let f = fx();
    let id = f.card(Assignee::Ai);
    f.check(id, "AC-1");
    f.check(id, "AC-2");
    let recorded = f
        .store
        .add_result(&f.project, id, final_input("All done."), now())
        .unwrap();
    assert!(recorded.created);
    assert!(f.store.questions(&f.project).unwrap().is_empty());
}

#[test]
fn progress_results_and_cards_of_a_person_are_not_gated() {
    let f = fx();
    let ai = f.card(Assignee::Ai);
    let mut progress = final_input("A first look.");
    progress.kind = ResultKind::Progress;
    assert!(
        f.store
            .add_result(&f.project, ai, progress, now())
            .unwrap()
            .created
    );
    let human = f.card(Assignee::Human);
    assert!(
        f.store
            .add_result(&f.project, human, final_input("Done by hand."), now())
            .unwrap()
            .created
    );
    assert!(f.store.questions(&f.project).unwrap().is_empty());
}

#[test]
fn a_done_card_takes_its_first_late_final_result_without_the_gate() {
    let f = fx();
    let id = f.card(Assignee::Ai);
    f.store
        .move_work_task_for_user(
            &f.project,
            id,
            Column::Done,
            ChangeContext {
                actor: Actor::Human,
                reason: "Done.".into(),
            },
            now(),
        )
        .unwrap();
    let recorded = f
        .store
        .add_result(&f.project, id, final_input("Written late."), now())
        .unwrap();
    assert!(recorded.created);
    assert!(f.store.questions(&f.project).unwrap().is_empty());
}
