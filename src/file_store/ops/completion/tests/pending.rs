//! A card that waits for an answer is left alone, then reconsidered when the answer arrives.

use super::*;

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
