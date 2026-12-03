//! Messages in the shared files: one `qa/Q-<n>/QA.md` for each question and each request, the
//! rules of who writes a reply and when, and how a task's waiting follows its questions.

#[path = "support/qa.rs"]
mod qa;

use std::fs;
use std::path::PathBuf;

use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState};
use board_core::error::CliError;
use board_core::file_store::qa::{AnswerVia, MessageView, QuestionStatus, RequestStatus};
use board_core::file_store::{
    Accepted, AnswerItem, AskInput, AskQuestion, FileStore, RequestImage, SendRequestInput,
};
use chrono::Utc;

/// A 1x1 PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x64, 0x60, 0xf8, 0x5f,
    0x0f, 0x00, 0x02, 0x87, 0x01, 0x80, 0xeb, 0x47, 0xba, 0x92, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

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
    let project = store.create_project("Messages", Utc::now()).unwrap().id;
    Fixture {
        _root: root,
        shared,
        store,
        project,
    }
}

impl Fixture {
    fn project_dir(&self) -> PathBuf {
        self.shared.join("projects").join(self.project.as_str())
    }

    fn file(&self, id: &str) -> String {
        fs::read_to_string(self.project_dir().join(format!("qa/{id}/QA.md"))).unwrap()
    }

    fn task(&self, title: &str) -> i64 {
        let id = self
            .store
            .create_task(
                &self.project,
                NewTask {
                    title: title.into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                Utc::now(),
            )
            .unwrap()
            .id;
        let ctx = ChangeContext {
            actor: Actor::Ai,
            reason: "Start".into(),
        };
        self.store
            .move_work_task(&self.project, id, Column::Doing, ctx, Utc::now())
            .unwrap();
        id
    }

    fn ask(&self, body: &str, choices: &[(&str, &str)], tasks: &[i64]) -> String {
        self.store
            .ask_questions(
                &self.project,
                AskInput {
                    held: false,
                    urgent: None,
                    kind: board_core::file_store::qa::QuestionKind::Decision,
                    actor: Actor::Ai,
                    questions: vec![AskQuestion {
                        body: body.into(),
                        choices: qa::choices(choices),
                        recommended_choice_id: None,
                        tasks: Vec::new(),
                        images: Vec::new(),
                    }],
                    tasks: tasks.to_vec(),
                },
                Utc::now(),
            )
            .unwrap()
            .remove(0)
            .id
    }

    fn answer(
        &self,
        id: &str,
        choice: Option<&str>,
        text: Option<&str>,
    ) -> Result<Vec<board_core::file_store::qa::QuestionView>, CliError> {
        self.store.answer_questions(
            &self.project,
            vec![AnswerItem {
                question_id: id.into(),
                choice_id: choice.map(str::to_string),
                text: text.map(str::to_string),
                images: Vec::new(),
            }],
            AnswerVia::Cli,
            Utc::now(),
        )
    }

    fn send(&self, text: &str) -> String {
        self.store
            .send_request(
                &self.project,
                SendRequestInput {
                    target: None,
                    agent_id: None,
                    text: text.into(),
                    images: Vec::new(),
                },
                Utc::now(),
            )
            .unwrap()
            .id
    }

    fn withdraw(&self, id: &str, actor: Actor) -> Result<(), CliError> {
        self.store
            .withdraw_message(&self.project, id, actor, Utc::now())
            .map(|_| ())
    }
}

#[test]
fn every_message_is_one_file_and_one_sequence_numbers_them() {
    let f = fixture();
    let task = f.task("Import");
    let asked = f
        .store
        .ask_questions(
            &f.project,
            AskInput {
                held: false,
                urgent: None,
                kind: board_core::file_store::qa::QuestionKind::Decision,
                actor: Actor::Ai,
                questions: vec![
                    AskQuestion {
                        body: "Keep the records?".into(),
                        choices: qa::choices(&[("keep", "Keep"), ("drop", "Drop")]),
                        recommended_choice_id: Some("keep".into()),
                        tasks: Vec::new(),
                        images: Vec::new(),
                    },
                    AskQuestion {
                        body: "Anything else to know?".into(),
                        choices: serde_json::from_str(
                            r#"[{"id":"a","label":"A"},{"id":"b","label":"B"}]"#,
                        )
                        .unwrap(),
                        recommended_choice_id: None,
                        tasks: Vec::new(),
                        images: Vec::new(),
                    },
                ],
                tasks: vec![task],
            },
            Utc::now(),
        )
        .unwrap();
    let ids: Vec<_> = asked.iter().map(|q| q.id.as_str()).collect();
    assert_eq!(ids, ["Q-1", "Q-2"]);
    assert_eq!(f.send("Add a reset link."), "Q-3");

    let qa_dir = f.project_dir().join("qa");
    let mut names: Vec<_> = fs::read_dir(&qa_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["Q-1", "Q-2", "Q-3"]);
    for id in ["Q-1", "Q-2", "Q-3"] {
        let entries: Vec<_> = fs::read_dir(qa_dir.join(id))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, ["QA.md"], "{id}");
    }

    let project: serde_json::Value =
        serde_json::from_slice(&fs::read(f.project_dir().join("project.json")).unwrap()).unwrap();
    assert_eq!(project["nextQuestionId"], 4);

    let q1 = f.file("Q-1");
    assert!(q1.starts_with("---\nfrom: ai\nto: human\n"), "{q1}");
    assert!(q1.contains(&format!("tasks:\n- {task}\n")), "{q1}");
    assert!(q1.contains("choices:\n- id: keep\n  label: Keep\n"), "{q1}");
    assert!(
        q1.contains("recommended: keep\nreply: null\nwithdrawnAt: null\n"),
        "{q1}"
    );
    assert!(q1.ends_with("---\n\nKeep the records?\n"), "{q1}");
    let q3 = f.file("Q-3");
    assert!(
        q3.starts_with("---\nfrom: human\nto: ai\nacceptedAt: null\nwithdrawnAt: null\n"),
        "{q3}"
    );
    assert!(q3.ends_with("---\n\nAdd a reset link.\n"), "{q3}");
    // The state is never stored.
    for text in [&q1, &q3] {
        assert!(
            !text.contains("status") && !text.contains("state"),
            "{text}"
        );
    }
    // The task refers to both questions, and neither request.json nor a kind exists.
    assert_eq!(
        f.store.task(&f.project, task).unwrap().question_ids,
        ["Q-1", "Q-2"]
    );
    assert!(!q1.contains("kind"));
}

#[test]
fn a_reply_picks_one_choice_and_the_choice_other_needs_a_note() {
    let f = fixture();
    let with = f.ask("Keep?", &[("keep", "Keep"), ("drop", "Drop")], &[]);
    let other = f.ask("Keep it?", &[("keep", "Keep"), ("drop", "Drop")], &[]);

    // No choice, with or without a note, is refused with the field and a reason.
    for text in [None, Some("   "), Some("Neither; ask legal.")] {
        let error = f.answer(&with, None, text).unwrap_err();
        assert!(
            matches!(&error, CliError::InvalidValue { field, reason } if field == "choice" && reason.contains("other")),
            "{error:?}"
        );
    }
    assert!(matches!(
        f.answer(&with, Some("nope"), None),
        Err(CliError::ChoiceUnknown { .. })
    ));
    // "other" without a note is refused too.
    for text in [None, Some("   ")] {
        let error = f.answer(&other, Some("other"), text).unwrap_err();
        assert!(
            matches!(&error, CliError::InvalidValue { field, reason } if field == "text" && !reason.is_empty()),
            "{error:?}"
        );
    }
    let long = "x".repeat(2001);
    assert!(matches!(
        f.answer(&other, Some("other"), Some(&long)),
        Err(CliError::InvalidValue { .. })
    ));
    // Nothing was written by the refusals.
    assert!(f.file(&with).contains("reply: null"));
    assert!(f.file(&other).contains("reply: null"));

    let views = f.answer(&with, Some("keep"), Some("Keep it.")).unwrap();
    assert_eq!(views[0].status, QuestionStatus::Answered);
    let reply = views[0].reply.as_ref().unwrap();
    assert_eq!(reply.choice_label.as_deref(), Some("Keep"));
    assert_eq!(reply.text.as_deref(), Some("Keep it."));
    assert!(
        f.file(&with)
            .contains("reply:\n  choice: keep\n  text: Keep it.\n  via: cli\n")
    );

    // "other" with a note answers in words.
    let views = f
        .answer(&other, Some("other"), Some("Neither; ask legal."))
        .unwrap();
    assert_eq!(views[0].status, QuestionStatus::Answered);
    let reply = views[0].reply.as_ref().unwrap();
    assert_eq!(reply.choice_id.as_deref(), Some("other"));
    assert_eq!(
        reply.choice_label.as_deref(),
        Some("Other (write in the note)")
    );
    assert_eq!(reply.text.as_deref(), Some("Neither; ask legal."));
    assert!(
        f.file(&other)
            .contains("reply:\n  choice: other\n  text: Neither; ask legal.\n")
    );
}

#[test]
fn a_reply_is_written_once_and_nothing_is_written_after_a_withdrawal() {
    let f = fixture();
    let answered = f.ask("Keep?", &[("keep", "Keep"), ("drop", "Drop")], &[]);
    let withdrawn = f.ask("Drop?", &[("yes", "Yes"), ("no", "No")], &[]);
    f.answer(&answered, Some("keep"), None).unwrap();
    let written = f.file(&answered);

    let again = f.answer(&answered, Some("drop"), None).unwrap_err();
    assert!(
        matches!(&again, CliError::QuestionAnswered { ids } if ids == std::slice::from_ref(&answered))
    );
    assert_eq!(f.file(&answered), written);

    f.withdraw(&withdrawn, Actor::Ai).unwrap();
    let after = f.answer(&withdrawn, Some("yes"), None).unwrap_err();
    assert!(matches!(after, CliError::QuestionWithdrawn { .. }));
    assert!(f.file(&withdrawn).contains("reply: null"));
    // A reply that was given cannot be withdrawn away.
    assert!(matches!(
        f.withdraw(&answered, Actor::Ai),
        Err(CliError::MessageClosed { .. })
    ));
    // Answers are checked together: one bad item writes nothing.
    let open = f.ask("Ship?", &[("yes", "Yes"), ("no", "No")], &[]);
    let result = f.store.answer_questions(
        &f.project,
        vec![
            AnswerItem {
                question_id: open.clone(),
                choice_id: Some("yes".into()),
                text: None,
                images: Vec::new(),
            },
            AnswerItem {
                question_id: answered.clone(),
                choice_id: Some("drop".into()),
                text: None,
                images: Vec::new(),
            },
        ],
        AnswerVia::Ui,
        Utc::now(),
    );
    assert!(result.is_err());
    assert!(f.file(&open).contains("reply: null"));
}

#[test]
fn a_question_is_withdrawn_by_an_agent_and_a_request_by_a_person() {
    let f = fixture();
    let question = f.ask("Keep?", &[("keep", "Keep"), ("drop", "Drop")], &[]);
    let request = f.send("Add a link.");

    assert!(matches!(
        f.withdraw(&question, Actor::Human),
        Err(CliError::AiOnly { .. })
    ));
    assert!(matches!(
        f.withdraw(&request, Actor::Ai),
        Err(CliError::HumanOnly { .. })
    ));
    assert!(f.file(&question).contains("withdrawnAt: null"));

    let first = f
        .store
        .withdraw_message(&f.project, &question, Actor::Ai, Utc::now())
        .unwrap();
    assert!(first.changed);
    let again = f
        .store
        .withdraw_message(&f.project, &question, Actor::Ai, Utc::now())
        .unwrap();
    assert!(!again.changed);
    f.withdraw(&request, Actor::Human).unwrap();
    assert!(!f.file(&request).contains("withdrawnAt: null"));
    assert!(matches!(
        f.withdraw("Q-99", Actor::Ai),
        Err(CliError::MessageNotFound { .. })
    ));
}

#[test]
fn a_request_is_accepted_once_by_one_agent() {
    let f = fixture();
    let request = f.send("Add a reset link.");
    let question = f.ask("Keep?", &[("keep", "Keep"), ("drop", "Drop")], &[]);

    assert!(matches!(
        f.store
            .accept_message(&f.project, &request, Actor::Human, Utc::now()),
        Err(CliError::AiOnly { .. })
    ));
    assert!(matches!(
        f.store
            .accept_message(&f.project, &question, Actor::Ai, Utc::now()),
        Err(CliError::QuestionOpen { .. })
    ));

    let accepted = f
        .store
        .accept_message(&f.project, &request, Actor::Ai, Utc::now())
        .unwrap();
    let Accepted::Request(accepted) = accepted else {
        panic!("a request")
    };
    assert_eq!(accepted.status, RequestStatus::Accepted);
    let text = f.file(&request);
    assert!(!text.contains("acceptedAt: null") && !text.contains("acceptedBy"));

    let second = f
        .store
        .accept_message(&f.project, &request, Actor::Ai, Utc::now())
        .unwrap_err();
    assert!(matches!(second, CliError::RequestAccepted { .. }));
    assert_eq!(f.file(&request), text);
    // An accepted request is closed: it cannot be withdrawn.
    assert!(matches!(
        f.withdraw(&request, Actor::Human),
        Err(CliError::MessageClosed { .. })
    ));

    let withdrawn = f.send("Never mind.");
    f.withdraw(&withdrawn, Actor::Human).unwrap();
    assert!(matches!(
        f.store
            .accept_message(&f.project, &withdrawn, Actor::Ai, Utc::now()),
        Err(CliError::RequestWithdrawn { .. })
    ));
}

#[test]
fn an_answer_is_accepted_once_and_a_chat_answer_is_accepted_as_it_is_written() {
    let f = fixture();
    let ui = f.ask("Keep?", &[("keep", "Keep"), ("drop", "Drop")], &[]);
    let open = f.ask("Which name?", &[], &[]);
    f.answer(&ui, Some("keep"), None).unwrap();
    assert!(!f.file(&ui).contains("acceptedAt"));

    assert!(matches!(
        f.store
            .accept_message(&f.project, &ui, Actor::Human, Utc::now()),
        Err(CliError::AiOnly { .. })
    ));
    assert!(matches!(
        f.store
            .accept_message(&f.project, &open, Actor::Ai, Utc::now()),
        Err(CliError::QuestionOpen { .. })
    ));
    let Accepted::Question(view) = f
        .store
        .accept_message(&f.project, &ui, Actor::Ai, Utc::now())
        .unwrap()
    else {
        panic!("a question")
    };
    assert!(view.reply.unwrap().accepted_at.is_some());
    let text = f.file(&ui);
    assert!(text.contains("  acceptedAt: "), "{text}");
    assert!(matches!(
        f.store
            .accept_message(&f.project, &ui, Actor::Ai, Utc::now()),
        Err(CliError::AnswerAccepted { .. })
    ));
    assert_eq!(f.file(&ui), text);

    // An answer an agent writes back from its chat is in its hands already.
    let chat = f.ask("Which colour?", &[], &[]);
    f.store
        .answer_questions(
            &f.project,
            vec![AnswerItem {
                question_id: chat.clone(),
                choice_id: Some("other".into()),
                text: Some("Blue".into()),
                images: Vec::new(),
            }],
            AnswerVia::Chat,
            Utc::now(),
        )
        .unwrap();
    assert!(f.file(&chat).contains("  acceptedAt: "));

    // The waits accept what they hand over, and only that.
    let later = f.ask("Ship it?", &[], &[]);
    f.answer(&later, Some("a"), Some("Yes")).unwrap();
    let ids = vec![open.clone(), ui.clone(), later.clone()];
    let written = f
        .store
        .accept_answers(&f.project, &ids, Utc::now())
        .unwrap();
    assert_eq!(written, vec![later.clone()]);
    assert!(!f.file(&open).contains("acceptedAt"));
}

#[test]
fn two_agents_never_both_take_one_request() {
    let f = fixture();
    let request = f.send("Add a reset link.");
    let winners: usize = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let store = FileStore::open(&f.shared);
                let (project, request) = (f.project.clone(), request.clone());
                scope.spawn(move || {
                    store
                        .accept_message(&project, &request, Actor::Ai, Utc::now())
                        .is_ok()
                })
            })
            .collect();
        handles
            .into_iter()
            .filter(|_| true)
            .map(|h| h.join().unwrap() as usize)
            .sum()
    });
    assert_eq!(winners, 1);
}

#[test]
fn a_request_keeps_its_images_next_to_it() {
    let f = fixture();
    let sent = f
        .store
        .send_request(
            &f.project,
            SendRequestInput {
                target: None,
                agent_id: None,
                text: "See ![](attachments/login.png)".into(),
                images: vec![RequestImage {
                    name: "login.png".into(),
                    bytes: PNG.to_vec(),
                }],
            },
            Utc::now(),
        )
        .unwrap();
    let dir = f.project_dir().join("qa").join(&sent.id);
    assert_eq!(fs::read(dir.join("attachments/login.png")).unwrap(), PNG);
    assert!(
        f.file(&sent.id)
            .ends_with("See ![](attachments/login.png)\n")
    );

    let send = |text: &str, images: Vec<RequestImage>| {
        f.store.send_request(
            &f.project,
            SendRequestInput {
                target: None,
                agent_id: None,
                text: text.into(),
                images,
            },
            Utc::now(),
        )
    };
    let image = |name: &str, bytes: &[u8]| RequestImage {
        name: name.into(),
        bytes: bytes.to_vec(),
    };
    assert!(send("x", vec![image("a.png", PNG), image("a.png", PNG)]).is_err());
    assert!(send("x", vec![image("notes.txt", b"hello")]).is_err());
    assert!(send("x", vec![image("../up.png", PNG)]).is_ok());
    assert!(send("x", vec![image(".hidden.png", PNG)]).is_err());
    assert!(send("   ", vec![]).is_err());
    assert!(send(&"x".repeat(20_001), vec![]).is_err());
}

#[test]
fn an_answer_keeps_its_images_with_the_question() {
    let f = fixture();
    let image = |name: &str, bytes: &[u8]| RequestImage {
        name: name.into(),
        bytes: bytes.to_vec(),
    };
    let answer = |id: &str, choice: Option<&str>, text: Option<&str>, images: Vec<RequestImage>| {
        f.store.answer_questions(
            &f.project,
            vec![AnswerItem {
                question_id: id.into(),
                choice_id: choice.map(str::to_string),
                text: text.map(str::to_string),
                images,
            }],
            AnswerVia::Ui,
            Utc::now(),
        )
    };
    let task = f.task("Wait for a decision");
    let choice = f.ask("Keep it?", &[("keep", "Keep"), ("drop", "Drop")], &[task]);
    let words = f.ask("What next?", &[], &[]);

    // A refused image writes nothing, and the question stays open.
    assert!(answer(&choice, Some("keep"), None, vec![image("n.txt", b"hello")]).is_err());
    assert!(
        answer(
            &choice,
            Some("keep"),
            None,
            vec![image("a.png", PNG), image("a.png", PNG)]
        )
        .is_err()
    );
    let dir = f.project_dir().join("qa").join(&choice);
    assert!(!dir.join("attachments").exists());
    assert_eq!(f.store.question(&f.project, &choice).unwrap().reply, None);

    let views = answer(&choice, Some("keep"), None, vec![image("shot.png", PNG)]).unwrap();
    let reply = views[0].reply.as_ref().unwrap();
    assert_eq!(reply.images, vec!["shot.png".to_string()]);
    assert_eq!(fs::read(dir.join("attachments/shot.png")).unwrap(), PNG);
    assert!(f.file(&choice).contains("images:\n  - shot.png"));
    let shown = f.store.question(&f.project, &choice).unwrap();
    assert_eq!(shown.reply.unwrap().images, vec!["shot.png".to_string()]);
    let (media, bytes) = f
        .store
        .message_attachment(&f.project, &choice, "shot.png")
        .unwrap();
    assert_eq!((media.as_str(), bytes.as_slice()), ("image/png", PNG));

    // An answer in words takes images too, and the paths for agents point at the files.
    let views = answer(
        &words,
        Some("other"),
        Some("Ship it"),
        vec![image("../a.png", PNG)],
    )
    .unwrap();
    let with_paths = views[0].clone().with_image_paths(&f.project_dir());
    let paths = &with_paths.reply.unwrap().image_paths;
    assert_eq!(paths.len(), 1);
    assert!(paths[0].ends_with("qa/Q-2/attachments/a.png") && paths[0].is_file());
}

#[test]
fn an_answer_image_named_like_a_held_one_is_renamed_not_replaced() {
    let f = fixture();
    let question = f.ask("What next?", &[], &[]);
    let dir = f
        .project_dir()
        .join("qa")
        .join(&question)
        .join("attachments");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("image.png"), b"held").unwrap();
    let image = |name: &str| RequestImage {
        name: name.into(),
        bytes: PNG.to_vec(),
    };
    let views = f
        .store
        .answer_questions(
            &f.project,
            vec![AnswerItem {
                question_id: question.clone(),
                choice_id: Some("a".into()),
                text: Some("See these".into()),
                images: vec![image("Image.png"), image("image-2.png")],
            }],
            AnswerVia::Ui,
            Utc::now(),
        )
        .unwrap();
    let names = views[0].reply.as_ref().unwrap().images.clone();
    assert_eq!(names, vec!["Image-3.png".to_string(), "image-2.png".into()]);
    assert_eq!(fs::read(dir.join("image.png")).unwrap(), b"held");
    assert_eq!(fs::read(dir.join("Image-3.png")).unwrap(), PNG);
    assert_eq!(fs::read(dir.join("image-2.png")).unwrap(), PNG);
}

#[test]
fn a_task_waits_for_an_unanswered_question_and_for_nothing_else() {
    let f = fixture();
    let task = f.task("Import");
    let request = f.send("Add a link.");
    let question = f.ask("Keep?", &[("keep", "Keep"), ("drop", "Drop")], &[task]);
    let waits = |f: &Fixture| f.store.task(&f.project, task).unwrap().awaiting_answer;
    assert!(waits(&f));

    f.answer(&question, Some("keep"), None).unwrap();
    assert!(!waits(&f));

    let second = f.ask("Drop?", &[("yes", "Yes"), ("no", "No")], &[task]);
    assert!(waits(&f));
    f.withdraw(&second, Actor::Ai).unwrap();
    assert!(!waits(&f));

    // A request is not a question: a task cannot refer to one.
    let err = f
        .store
        .link_questions(
            &f.project,
            task,
            std::slice::from_ref(&request),
            true,
            Actor::Ai,
            Utc::now(),
        )
        .unwrap_err();
    assert!(matches!(err, CliError::MessageTypeMismatch { .. }));

    // A question file that cannot be read keeps the task waiting.
    let third = f.ask("Ship?", &[("yes", "Yes"), ("no", "No")], &[task]);
    f.answer(&third, Some("yes"), None).unwrap();
    assert!(!waits(&f));
    fs::write(
        f.project_dir().join("qa").join(&third).join("QA.md"),
        "broken",
    )
    .unwrap();
    assert!(waits(&f));
}

#[test]
fn linking_keeps_the_question_and_the_task_in_step() {
    let f = fixture();
    let first = f.task("First");
    let second = f.task("Second");
    let question = f.ask("Keep?", &[("keep", "Keep"), ("drop", "Drop")], &[first]);
    assert!(f.file(&question).contains(&format!("tasks:\n- {first}\n")));

    f.store
        .link_questions(
            &f.project,
            second,
            std::slice::from_ref(&question),
            true,
            Actor::Ai,
            Utc::now(),
        )
        .unwrap();
    let both = format!("tasks:\n- {first}\n- {second}\n");
    assert!(f.file(&question).contains(&both), "{}", f.file(&question));
    assert!(f.store.task(&f.project, second).unwrap().awaiting_answer);
    f.store
        .link_questions(
            &f.project,
            first,
            std::slice::from_ref(&question),
            false,
            Actor::Ai,
            Utc::now(),
        )
        .unwrap();
    assert!(f.file(&question).contains(&format!("tasks:\n- {second}\n")));
    assert_eq!(
        f.store.task(&f.project, first).unwrap().agent_status,
        RunState::Idle
    );
    assert!(matches!(
        f.store.link_questions(
            &f.project,
            first,
            &["Q-77".into()],
            true,
            Actor::Ai,
            Utc::now()
        ),
        Err(CliError::MessageNotFound { .. })
    ));
}

#[test]
fn messages_are_listed_and_shown_by_kind() {
    let f = fixture();
    let question = f.ask("Keep?", &[("keep", "Keep"), ("drop", "Drop")], &[]);
    let request = f.send("Add a link.");
    let all = f.store.messages(&f.project).unwrap();
    assert_eq!(all.len(), 2);
    assert!(matches!(&all[0], MessageView::Question(q) if q.id == question));
    assert!(matches!(&all[1], MessageView::Request(r) if r.id == request));
    assert_eq!(all[0].state(), "open");
    assert!(matches!(
        f.store.question(&f.project, &request),
        Err(CliError::MessageTypeMismatch { .. })
    ));
    assert!(matches!(
        f.store.request(&f.project, &question),
        Err(CliError::MessageTypeMismatch { .. })
    ));
    f.answer(&question, Some("keep"), None).unwrap();
    assert_eq!(f.store.messages(&f.project).unwrap()[0].state(), "closed");
    assert_eq!(f.store.questions(&f.project).unwrap().len(), 1);
}

#[test]
fn a_refused_ask_writes_nothing_and_reserves_no_number() {
    let f = fixture();
    let task = f.task("Import");
    let draft = f
        .store
        .create_task(
            &f.project,
            NewTask {
                title: "Draft".into(),
                description:
                    "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n"
                        .into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: Some(board_core::domain::Draft::Human),
            },
            Utc::now(),
        )
        .unwrap()
        .id;
    let ask = |actor: Actor, questions: Vec<AskQuestion>, tasks: Vec<i64>| {
        f.store.ask_questions(
            &f.project,
            AskInput {
                held: false,
                urgent: None,
                kind: board_core::file_store::qa::QuestionKind::Decision,
                actor,
                questions,
                tasks,
            },
            Utc::now(),
        )
    };
    let q = |body: &str, choices: &[(&str, &str)], recommended: Option<&str>| AskQuestion {
        body: body.into(),
        choices: qa::choices(choices),
        recommended_choice_id: recommended.map(str::to_string),
        tasks: Vec::new(),
        images: Vec::new(),
    };
    let two = [("a", "A"), ("b", "B")];
    assert!(matches!(
        ask(Actor::Human, vec![q("Ok?", &two, None)], vec![task]),
        Err(CliError::AiOnly { .. })
    ));
    for bad in [
        vec![],
        vec![q("   ", &two, None)],
        vec![q("One choice?", &[("a", "A")], None)],
        vec![q("Unknown pick?", &two, Some("c"))],
        (0..21).map(|n| q(&format!("Q{n}?"), &two, None)).collect(),
    ] {
        assert!(matches!(
            ask(Actor::Ai, bad, vec![task]),
            Err(CliError::InvalidValue { .. })
        ));
    }
    assert!(matches!(
        ask(Actor::Ai, vec![q("Ok?", &two, None)], vec![task + 40]),
        Err(CliError::TaskNotFound { .. })
    ));
    assert!(matches!(
        ask(Actor::Ai, vec![q("Ok?", &two, None)], vec![draft]),
        Err(CliError::TaskIsDraft { .. })
    ));

    assert!(
        !f.project_dir().join("qa").exists()
            || fs::read_dir(f.project_dir().join("qa"))
                .unwrap()
                .next()
                .is_none()
    );
    let project: serde_json::Value =
        serde_json::from_slice(&fs::read(f.project_dir().join("project.json")).unwrap()).unwrap();
    assert_eq!(project["nextQuestionId"], 1);
    assert_eq!(f.ask("Fine?", &two, &[task]), "Q-1");
}

#[test]
fn a_question_copied_into_history_keeps_which_question_an_image_came_from() {
    let f = fixture();
    let task = f.task("Wait for a decision");
    let image = || RequestImage {
        name: "layout.png".into(),
        bytes: PNG.to_vec(),
    };
    let ask = |body: &str, images: Vec<RequestImage>| AskQuestion {
        body: body.into(),
        choices: serde_json::from_str(r#"[{"id":"a","label":"A"},{"id":"b","label":"B"}]"#)
            .unwrap(),
        recommended_choice_id: None,
        tasks: Vec::new(),
        images,
    };
    let asked = f
        .store
        .ask_questions(
            &f.project,
            AskInput {
                held: false,
                urgent: None,
                kind: board_core::file_store::qa::QuestionKind::Decision,
                actor: Actor::Ai,
                questions: vec![
                    ask("First ![](attachments/layout.png)", vec![image()]),
                    ask(
                        "Second ![](attachments/layout.png) ![](attachments/gone.png)",
                        vec![image()],
                    ),
                ],
                tasks: vec![task],
            },
            Utc::now(),
        )
        .unwrap();
    let history = f.store.task(&f.project, task).unwrap().history;
    let reasons: Vec<&str> = history.iter().map(|h| h.reason.as_str()).collect();
    assert!(
        reasons
            .iter()
            .any(|r| r.contains("![](attachments/Q-1/layout.png)"))
    );
    assert!(reasons.iter().any(|r| {
        r.contains("![](attachments/Q-2/layout.png)") && r.contains("![](attachments/gone.png)")
    }));
    // The question file itself keeps the body as it was written.
    assert!(
        f.file(&asked[0].id)
            .contains("First ![](attachments/layout.png)")
    );

    // Answering copies the body again, and keeps the question there too.
    f.store
        .answer_questions(
            &f.project,
            vec![AnswerItem {
                question_id: asked[0].id.clone(),
                choice_id: Some("other".into()),
                text: Some("Ship it".into()),
                images: Vec::new(),
            }],
            AnswerVia::Ui,
            Utc::now(),
        )
        .unwrap();
    let history = f.store.task(&f.project, task).unwrap().history;
    assert!(history.iter().any(|h| {
        h.reason.contains("Answered a question") && h.reason.contains("attachments/Q-1/layout.png")
    }));
}

#[test]
fn a_released_held_question_keeps_which_question_an_image_came_from() {
    let f = fixture();
    let task = f.task("Wait for a decision");
    f.store
        .ask_questions(
            &f.project,
            AskInput {
                held: true,
                urgent: None,
                kind: board_core::file_store::qa::QuestionKind::Decision,
                actor: Actor::Ai,
                questions: vec![AskQuestion {
                    body: "Held ![](attachments/layout.png) ![](attachments/gone.png)".into(),
                    choices: serde_json::from_str(
                        r#"[{"id":"a","label":"A"},{"id":"b","label":"B"}]"#,
                    )
                    .unwrap(),
                    recommended_choice_id: None,
                    tasks: Vec::new(),
                    images: vec![RequestImage {
                        name: "layout.png".into(),
                        bytes: PNG.to_vec(),
                    }],
                }],
                tasks: vec![task],
            },
            Utc::now(),
        )
        .unwrap();
    assert!(
        f.store
            .task(&f.project, task)
            .unwrap()
            .history
            .iter()
            .all(|h| !h.reason.contains("Held"))
    );
    f.store
        .release_held_questions(&f.project, Utc::now())
        .unwrap();
    let history = f.store.task(&f.project, task).unwrap().history;
    assert!(history.iter().any(|h| {
        h.reason.contains("![](attachments/Q-1/layout.png)")
            && h.reason.contains("![](attachments/gone.png)")
    }));
}
