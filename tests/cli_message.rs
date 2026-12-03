//! `agboard message ...`: asking, answering, withdrawing, sending and accepting, and the JSON
//! each command prints.

mod common;

use std::path::Path;

use common::{connect_default_agent, demo_project, json_ok, run_cli, run_cli_with_connection};
use serde_json::{Value, json};

const TWO: &str = r#"{"questions":[
  {"body":"Keep the data?","choices":[{"id":"keep","label":"Keep"},{"id":"drop","label":"Drop"}],"recommendedChoiceId":"keep"},
  {"body":"Anything else to know?","choices":[{"id":"yes","label":"Yes"},{"id":"no","label":"No"}]}
]}"#;

/// A 1x1 PNG.
const PNG: [u8; 70] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x64, 0x60, 0xf8, 0x5f,
    0x0f, 0x00, 0x02, 0x87, 0x01, 0x80, 0xeb, 0x47, 0xba, 0x92, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

fn msg(home: &Path, args: &[&str]) -> (i32, String, String) {
    let mut all = vec!["--project", "Demo", "message"];
    all.extend_from_slice(args);
    if uses_agent_connection(args) {
        let secret = connect_default_agent(home, "Demo");
        let (code, out, err) = run_cli_with_connection(home, &secret, &all);
        (code, out, err)
    } else {
        run_cli(home, &all)
    }
}

fn msg_json(home: &Path, args: &[&str]) -> Value {
    let mut all = vec!["--project", "Demo", "--json", "message"];
    all.extend_from_slice(args);
    if uses_agent_connection(args) {
        let secret = connect_default_agent(home, "Demo");
        let (code, out, err) = run_cli_with_connection(home, &secret, &all);
        assert_eq!(code, 0, "{args:?} failed: {err}");
        serde_json::from_str(&out).unwrap_or_else(|_| panic!("not JSON: {out}"))
    } else {
        json_ok(home, &all[..])
    }
}

fn uses_agent_connection(args: &[&str]) -> bool {
    args.windows(2).any(|pair| pair == ["--actor", "ai"])
        || args.iter().any(|arg| matches!(*arg, "link" | "unlink"))
}

fn json_error(home: &Path, args: &[&str]) -> (i32, String) {
    if uses_agent_connection(args) {
        let secret = connect_default_agent(home, "Demo");
        let (code, _out, err) =
            run_cli_with_connection(home, &secret, &[&["--json"], args].concat());
        assert_ne!(code, 0, "{args:?} unexpectedly succeeded");
        let value: Value = serde_json::from_str(&err).unwrap();
        (code, value["error"]["code"].as_str().unwrap().to_string())
    } else {
        common::json_error(home, args)
    }
}

fn ask(home: &Path) {
    let (code, out, err) = msg(
        home,
        &[
            "ask",
            "--actor",
            "ai",
            "--task",
            "1",
            "--questions-json",
            TWO,
            "--no-wait",
            "--kind",
            "decision",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let first: Value = serde_json::from_str(out.lines().next().unwrap()).unwrap();
    assert_eq!(first["type"], "registered");
    assert_eq!(
        first["questions"],
        json!([{"id": "Q-1", "kind": "decision"}, {"id": "Q-2", "kind": "decision"}])
    );
    assert_eq!(first["resumed"], false);
}

#[test]
fn one_ask_makes_one_message_for_each_question() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    ask(home.path());

    let listed = msg_json(home.path(), &["ls"]);
    let ids: Vec<_> = listed["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["Q-1", "Q-2"]);
    assert_eq!(listed["messages"][0]["type"], "question");
    assert_eq!(listed["messages"][0]["recommendedChoiceId"], "keep");
    assert_eq!(listed["messages"][0]["referencedBy"], json!([1]));
    // The board adds the reserved last choice to every question.
    assert_eq!(
        listed["messages"][1]["choices"],
        json!([
            {"id": "yes", "label": "Yes"},
            {"id": "no", "label": "No"},
            {"id": "other", "label": "Other (write in the note)"}
        ])
    );

    let shown = msg_json(home.path(), &["show", "Q-1"]);
    assert_eq!(shown["question"]["body"], "Keep the data?");
    assert_eq!(shown["question"]["status"], "open");
    assert_eq!(shown["question"]["reply"], Value::Null);
    let human = msg(home.path(), &["show", "Q-1"]).1;
    assert!(human.contains("Q-1 (question, open)") && human.contains("keep: Keep (recommended)"));

    let task = json_ok(home.path(), &["--project", "Demo", "show", "1", "--json"]);
    assert_eq!(task["task"]["openQuestionIds"], json!(["Q-1", "Q-2"]));
    assert_eq!(task["task"]["awaitingAnswer"], true);

    // The old command and its flags are gone.
    let (code, _, _) = run_cli(home.path(), &["--project", "Demo", "qa", "ls"]);
    assert_ne!(code, 0);
    let (code, _, _) = msg(
        home.path(),
        &[
            "ask",
            "--actor",
            "ai",
            "--request-json",
            TWO,
            "--no-wait",
            "--kind",
            "decision",
        ],
    );
    assert_ne!(code, 0);
    // A person cannot ask.
    let (code, error) = json_error(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "ask",
            "--actor",
            "human",
            "--questions-json",
            TWO,
            "--no-wait",
            "--kind",
            "decision",
        ],
    );
    assert_eq!((code, error.as_str()), (1, "ai_only"));
}

#[test]
fn an_answer_is_one_question_at_a_time_and_the_first_one_stands() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    ask(home.path());

    let answered = msg_json(
        home.path(),
        &[
            "answer", "Q-1", "--actor", "human", "--via", "chat", "--choice", "keep",
        ],
    );
    assert_eq!(answered["questions"][0]["reply"]["choiceLabel"], "Keep");
    assert_eq!(answered["questions"][0]["reply"]["via"], "chat");
    let text = msg_json(
        home.path(),
        &[
            "answer", "Q-2", "--actor", "human", "--via", "cli", "--choice", "other", "--text",
            "Nothing.",
        ],
    );
    assert_eq!(text["questions"][0]["status"], "answered");

    let (code, _, err) = msg(
        home.path(),
        &[
            "answer", "Q-1", "--actor", "human", "--via", "cli", "--choice", "drop", "--json",
        ],
    );
    assert_eq!(code, 1);
    let refused: Value = serde_json::from_str(&err).unwrap();
    assert_eq!(refused["error"]["code"], "question_answered");
    assert_eq!(refused["questions"][0]["reply"]["choiceId"], "keep");

    let task = json_ok(home.path(), &["--project", "Demo", "show", "1", "--json"]);
    assert_eq!(task["task"]["openQuestionIds"], json!([]));
    // Both are closed, so a wait ends at once with the answers, without a server.
    let (code, out, _) = msg(home.path(), &["wait", "Q-1", "Q-2", "--json"]);
    assert_eq!(code, 0);
    let last: Value = serde_json::from_str(out.lines().last().unwrap()).unwrap();
    assert_eq!(last["type"], "answered");
    assert_eq!(last["ids"], json!(["Q-1", "Q-2"]));
    assert_eq!(last["answers"][0]["choiceId"], "keep");
    assert_eq!(last["answers"][1]["text"], "Nothing.");
}

#[test]
fn an_answer_can_carry_images_the_waiting_agent_receives() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    ask(home.path());
    let image = home.path().join("sketch.png");
    std::fs::write(&image, PNG).unwrap();
    let image = image.to_str().unwrap();
    let answered = msg_json(
        home.path(),
        &[
            "answer",
            "Q-2",
            "--actor",
            "human",
            "--via",
            "chat",
            "--choice",
            "other",
            "--text",
            "Like this.",
            "--image",
            image,
        ],
    );
    assert_eq!(
        answered["questions"][0]["reply"]["images"],
        json!(["sketch.png"])
    );
    let (code, out, _) = msg(home.path(), &["wait", "Q-2", "--json"]);
    assert_eq!(code, 0);
    let last: Value = serde_json::from_str(out.lines().last().unwrap()).unwrap();
    assert_eq!(last["answers"][0]["images"], json!(["sketch.png"]));
    let path = last["answers"][0]["imagePaths"][0].as_str().unwrap();
    assert!(path.ends_with("sketch.png") && std::path::Path::new(path).is_file());
    // A file that is not an image is refused before anything is saved.
    let text = home.path().join("notes.txt");
    std::fs::write(&text, b"hello").unwrap();
    let (code, _, _) = msg(
        home.path(),
        &[
            "answer",
            "Q-1",
            "--actor",
            "human",
            "--via",
            "cli",
            "--choice",
            "keep",
            "--image",
            text.to_str().unwrap(),
        ],
    );
    assert_ne!(code, 0);
}

#[test]
fn every_answer_picks_a_choice_and_other_carries_the_answer_in_its_note() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    ask(home.path());
    let answer_args = |extra: &[&'static str]| {
        let mut args = vec![
            "--project",
            "Demo",
            "message",
            "answer",
            "Q-1",
            "--actor",
            "human",
            "--via",
            "chat",
            "--json",
        ];
        args.extend_from_slice(extra);
        args
    };
    // No choice, with or without a note, and other without a note: each refused with a reason.
    for (extra, field) in [
        (&[][..], "choice"),
        (&["--text", "Neither; ask legal."][..], "choice"),
        (&["--choice", "other"][..], "text"),
    ] {
        let (code, _, err) = run_cli(home.path(), &answer_args(extra));
        assert_eq!(code, 2, "{err}");
        let error: Value = serde_json::from_str(err.trim()).unwrap();
        assert_eq!(error["error"]["code"], "invalid_value", "{err}");
        assert!(
            error["error"]["message"]
                .as_str()
                .unwrap()
                .starts_with(field),
            "{err}"
        );
        assert!(!error["error"]["reason"].as_str().unwrap().is_empty());
    }
    // An answer in the chat that matches no choice is recorded as other with its words.
    let answered = msg_json(
        home.path(),
        &[
            "answer",
            "Q-1",
            "--actor",
            "human",
            "--via",
            "chat",
            "--choice",
            "other",
            "--text",
            "Neither; ask legal.",
        ],
    );
    let reply = &answered["questions"][0]["reply"];
    assert_eq!(reply["choiceId"], "other");
    assert_eq!(reply["choiceLabel"], "Other (write in the note)");
    assert_eq!(reply["text"], "Neither; ask legal.");
    let shown = msg_json(home.path(), &["show", "Q-1"]);
    assert_eq!(shown["question"]["reply"]["text"], "Neither; ask legal.");
    assert_eq!(shown["question"]["reply"]["choiceId"], "other");
    let (code, plain, _) = msg(home.path(), &["show", "Q-1"]);
    assert_eq!(code, 0);
    assert!(plain.contains("Neither; ask legal."), "{plain}");
    // An unknown choice is still refused, even with a note.
    let (_, error) = json_error(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "answer",
            "Q-2",
            "--actor",
            "human",
            "--via",
            "cli",
            "--choice",
            "nope",
            "--text",
            "x",
        ],
    );
    assert_eq!(error, "choice_unknown");
    // A wait returns the answer in words.
    let (_, out, _) = msg(home.path(), &["wait", "Q-1", "--json"]);
    let last: Value = serde_json::from_str(out.lines().last().unwrap()).unwrap();
    assert_eq!(last["answers"][0]["choiceId"], "other");
    assert_eq!(last["answers"][0]["text"], "Neither; ask legal.");
}

#[test]
fn a_withdrawn_question_ends_a_wait_with_exit_6() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    ask(home.path());
    msg_json(
        home.path(),
        &[
            "answer", "Q-1", "--actor", "human", "--via", "cli", "--choice", "keep",
        ],
    );
    let withdrawn = msg_json(home.path(), &["withdraw", "Q-2", "--actor", "ai"]);
    assert_eq!(withdrawn["question"]["status"], "withdrawn");
    let (code, out, _) = msg(home.path(), &["wait", "Q-1", "Q-2", "--json"]);
    assert_eq!(code, 6);
    let last: Value = serde_json::from_str(out.lines().last().unwrap()).unwrap();
    assert_eq!(last["type"], "withdrawn");
    assert_eq!(last["ids"], json!(["Q-2"]));
    assert_eq!(last["answers"][0]["id"], "Q-1");

    let (_, error) = json_error(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "withdraw",
            "Q-1",
            "--actor",
            "ai",
        ],
    );
    assert_eq!(error, "message_closed");
    let (_, error) = json_error(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "withdraw",
            "Q-2",
            "--actor",
            "human",
        ],
    );
    assert_eq!(error, "ai_only");
    let (code, error) = json_error(
        home.path(),
        &["--project", "Demo", "message", "show", "Q-9"],
    );
    assert_eq!((code, error.as_str()), (3, "message_not_found"));
}

#[test]
fn a_person_sends_a_request_and_one_agent_accepts_it() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let image = home.path().join("login.png");
    std::fs::write(&image, PNG).unwrap();
    let body = home.path().join("request.md");
    std::fs::write(&body, "Add a reset link.\n\n![](attachments/login.png)\n").unwrap();

    let sent = msg_json(
        home.path(),
        &[
            "send",
            "--actor",
            "human",
            "--text-file",
            body.to_str().unwrap(),
            "--image",
            image.to_str().unwrap(),
        ],
    );
    assert_eq!(sent["request"]["id"], "Q-1");
    assert_eq!(sent["request"]["type"], "request");
    assert_eq!(sent["request"]["status"], "open");
    assert_eq!(sent["request"]["from"], "human");
    let shared = home.path().join("shared/projects");
    let project = std::fs::read_dir(&shared)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(project.join("qa/Q-1/attachments/login.png").is_file());
    assert!(
        std::fs::read_to_string(project.join("qa/Q-1/QA.md"))
            .unwrap()
            .contains("from: human")
    );

    let listed = msg_json(home.path(), &["ls", "--type", "request"]);
    assert_eq!(listed["messages"][0]["id"], "Q-1");
    let accepted = msg_json(home.path(), &["accept", "Q-1", "--actor", "ai"]);
    assert_eq!(accepted["request"]["status"], "accepted");
    assert!(accepted["request"]["acceptedAt"].is_string());
    assert!(accepted["request"].get("acceptedBy").is_none());
    let (code, error) = json_error(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "accept",
            "Q-1",
            "--actor",
            "ai",
        ],
    );
    assert_eq!((code, error.as_str()), (1, "request_accepted"));
    assert_eq!(msg_json(home.path(), &["ls"])["messages"], json!([]));
    let closed = msg_json(home.path(), &["ls", "--status", "closed"]);
    assert_eq!(closed["messages"][0]["status"], "accepted");

    // A request is withdrawn by a person, until an agent takes it.
    let second = msg_json(
        home.path(),
        &["send", "--actor", "human", "--text", "Never mind."],
    );
    assert_eq!(second["request"]["id"], "Q-2");
    let (_, error) = json_error(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "withdraw",
            "Q-2",
            "--actor",
            "ai",
        ],
    );
    assert_eq!(error, "human_only");
    let gone = msg_json(home.path(), &["withdraw", "Q-2", "--actor", "human"]);
    assert_eq!(gone["request"]["status"], "withdrawn");
    let (_, error) = json_error(
        home.path(),
        &[
            "--project",
            "Demo",
            "message",
            "accept",
            "Q-2",
            "--actor",
            "ai",
        ],
    );
    assert_eq!(error, "request_withdrawn");
}

#[test]
fn sending_without_a_plan_warns_and_saves_the_open_request() {
    const WARNING: &str = "This request will not be planned. Send it from the board or add --plan.";
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());

    let (code, out, err) = msg(
        home.path(),
        &[
            "send",
            "--actor",
            "human",
            "--text",
            "Add an export feature.",
        ],
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains(WARNING), "{out}");
    let shown = msg_json(home.path(), &["show", "Q-1"]);
    assert_eq!(shown["request"]["status"], "open");
    assert_eq!(shown["request"]["body"], "Add an export feature.");

    let sent = msg_json(
        home.path(),
        &["send", "--actor", "human", "--text", "Fix the typo."],
    );
    assert_eq!(sent["request"]["status"], "open");
    assert_eq!(sent["warning"], WARNING);
}

#[test]
fn a_note_cannot_start_planning_and_an_agent_needs_plan() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let send = [
        "send",
        "--actor",
        "human",
        "--text",
        "Check the screenshots.",
    ];

    for flags in [["--plan", "--task", "1"].as_slice(), &["--agent", "A-1"]] {
        let (code, _, err) = msg(home.path(), &[send.as_slice(), flags].concat());
        assert_ne!(code, 0);
        for flag in flags.iter().filter(|flag| flag.starts_with("--")) {
            assert!(err.contains(flag), "{err}");
        }
        assert!(err.contains("--plan"), "{err}");
    }
    assert_eq!(
        msg_json(home.path(), &["ls", "--status", "all"])["messages"],
        json!([])
    );

    let note = msg_json(home.path(), &[send.as_slice(), &["--task", "1"]].concat());
    assert_eq!(note["request"]["targetTaskId"], 1);
    assert!(note.get("warning").is_none(), "{note}");
}

#[test]
fn link_and_unlink_change_what_a_task_waits_for() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let (code, _, err) = msg(
        home.path(),
        &[
            "ask",
            "--actor",
            "ai",
            "--questions-json",
            TWO,
            "--no-wait",
            "--kind",
            "decision",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let task =
        |home: &Path| json_ok(home, &["--project", "Demo", "show", "1", "--json"])["task"].clone();
    assert_eq!(task(home.path())["agentStatus"], "idle");

    let linked = msg_json(home.path(), &["link", "Q-1", "--task", "1"]);
    assert_eq!(linked["task"]["questionIds"], json!(["Q-1"]));
    assert_eq!(task(home.path())["awaitingAnswer"], true);
    let unlinked = msg_json(home.path(), &["unlink", "Q-1", "--task", "1"]);
    assert_eq!(unlinked["task"]["questionIds"], json!([]));
    assert_eq!(task(home.path())["agentStatus"], "idle");

    msg_json(
        home.path(),
        &["send", "--actor", "human", "--text", "A request"],
    );
    let (_, error) = json_error(
        home.path(),
        &["--project", "Demo", "message", "link", "Q-3", "--task", "1"],
    );
    assert_eq!(error, "message_type_mismatch");
}

fn project_dir(home: &Path) -> std::path::PathBuf {
    std::fs::read_dir(home.join("shared/projects"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
}

#[test]
fn a_question_carries_images_stored_under_its_own_folder() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let image = home.path().join("mock.png");
    std::fs::write(&image, PNG).unwrap();
    let questions = json!({"questions": [
        {"body": "Which layout?\n\n![mock](attachments/mock.png)", "images": [image.to_str().unwrap()],
         "choices": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}]},
        {"body": "Anything else?", "choices": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}]}
    ]})
    .to_string();
    let (code, _, err) = msg(
        home.path(),
        &[
            "ask",
            "--actor",
            "ai",
            "--task",
            "1",
            "--questions-json",
            &questions,
            "--no-wait",
            "--kind",
            "decision",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let project = project_dir(home.path());
    assert_eq!(
        std::fs::read(project.join("qa/Q-1/attachments/mock.png")).unwrap(),
        PNG
    );
    assert!(!project.join("qa/Q-2/attachments").exists());
    assert!(
        std::fs::read_to_string(project.join("qa/Q-1/QA.md"))
            .unwrap()
            .contains("![mock](attachments/mock.png)")
    );
    let shown = msg_json(home.path(), &["show", "Q-1"]);
    assert!(
        shown["question"]["body"]
            .as_str()
            .unwrap()
            .contains("attachments/mock.png")
    );
    // No staging folder is left behind.
    let staging = project.join(".internal/request-staging");
    assert!(!staging.exists() || std::fs::read_dir(staging).unwrap().next().is_none());
}

#[test]
fn a_question_refuses_images_that_are_not_pictures_and_registers_nothing() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let text = home.path().join("notes.png");
    std::fs::write(&text, b"not a picture").unwrap();
    let svg = home.path().join("mock.svg");
    std::fs::write(&svg, b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
    for file in [&text, &svg] {
        let questions =
            json!({"questions": [{"body": "Which?", "images": [file.to_str().unwrap()]}]})
                .to_string();
        let (code, _, _) = msg(
            home.path(),
            &[
                "ask",
                "--actor",
                "ai",
                "--questions-json",
                &questions,
                "--no-wait",
                "--kind",
                "decision",
            ],
        );
        assert_ne!(code, 0, "{file:?}");
    }
    let missing =
        json!({"questions": [{"body": "Which?", "images": ["/no/such/file.png"]}]}).to_string();
    let (code, _, _) = msg(
        home.path(),
        &[
            "ask",
            "--actor",
            "ai",
            "--questions-json",
            &missing,
            "--no-wait",
            "--kind",
            "decision",
        ],
    );
    assert_ne!(code, 0);
    assert!(!project_dir(home.path()).join("qa").exists());
    assert_eq!(msg_json(home.path(), &["ls"])["messages"], json!([]));
}

#[test]
fn a_question_refuses_too_many_or_duplicate_images() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let one = home.path().join("a.png");
    std::fs::write(&one, PNG).unwrap();
    let many: Vec<&str> = (0..21).map(|_| one.to_str().unwrap()).collect();
    let upper = home.path().join("A.png");
    std::fs::write(&upper, PNG).unwrap();
    for images in [
        many,
        vec![one.to_str().unwrap(), one.to_str().unwrap()],
        vec![one.to_str().unwrap(), upper.to_str().unwrap()],
    ] {
        let questions = json!({"questions": [{"body": "Which?", "choices": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}], "images": images}]}).to_string();
        let (code, _, _) = msg(
            home.path(),
            &[
                "ask",
                "--actor",
                "ai",
                "--questions-json",
                &questions,
                "--no-wait",
                "--kind",
                "decision",
            ],
        );
        assert_ne!(code, 0);
    }
    assert_eq!(msg_json(home.path(), &["ls"])["messages"], json!([]));
}

#[test]
fn a_question_needs_two_to_nine_choices_and_never_offers_other() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let choice = |id: String| json!({"id": id, "label": format!("Choice {id}")});
    let numbered = |n: usize| (0..n).map(|i| choice(format!("c{i}"))).collect::<Vec<_>>();
    let cases = [
        (json!({"body": "Which?"}), "questions[0].choices"),
        (
            json!({"body": "Which?", "choices": numbered(1)}),
            "questions[0].choices",
        ),
        (
            json!({"body": "Which?", "choices": numbered(10)}),
            "questions[0].choices",
        ),
        (
            json!({"body": "Which?", "choices": [choice("a".into()), choice("other".into())]}),
            "questions[0].choices.id",
        ),
        (
            json!({"body": "Which?", "choices": numbered(2), "recommendedChoiceId": "other"}),
            "questions[0].recommendedChoiceId",
        ),
    ];
    for (question, field) in cases {
        let questions = json!({"questions": [question]}).to_string();
        let (code, _, err) = msg(
            home.path(),
            &[
                "ask",
                "--actor",
                "ai",
                "--questions-json",
                &questions,
                "--no-wait",
                "--kind",
                "decision",
                "--json",
            ],
        );
        assert_ne!(code, 0, "{questions}");
        let error: Value = serde_json::from_str(&err).unwrap();
        assert_eq!(error["error"]["code"], "invalid_value", "{err}");
        assert!(
            error["error"]["message"]
                .as_str()
                .unwrap()
                .starts_with(field),
            "{err}"
        );
        assert!(!error["error"]["reason"].as_str().unwrap().is_empty());
    }
    assert_eq!(msg_json(home.path(), &["ls"])["messages"], json!([]));

    // Nine choices are the most an agent offers: with other the question has ten.
    let questions = json!({"questions": [{"body": "Which?", "choices": numbered(9)}]}).to_string();
    let (code, _, err) = msg(
        home.path(),
        &[
            "ask",
            "--actor",
            "ai",
            "--questions-json",
            &questions,
            "--no-wait",
            "--kind",
            "decision",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let shown = msg_json(home.path(), &["show", "Q-1"]);
    let stored = shown["question"]["choices"].as_array().unwrap();
    assert_eq!(stored.len(), 10);
    assert_eq!(stored[9]["id"], "other");
}
