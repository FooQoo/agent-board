//! A card whose agent runs with an external provider: a CLI that speaks ACP over stdio and is
//! registered in the provider registry. The provider here is `tests/fixtures/fake_acp_agent.py`,
//! started through `python3`; the board names no provider of its own. Each test runs in its own
//! process, so the environment changes are private.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use board_core::system::scheduler::SchedulerStore;
use board_core::system::{store::RuntimeStore, store::WorkId};
use chrono::Utc;
use common::{Running, multipart};
use serde_json::{Value, json};

/// What a test chooses: the fake provider's script and the entry of the registry.
struct Setup {
    mode: &'static str,
    steering: bool,
    commands: &'static str,
    /// Extra keys of the registry entry, besides the command.
    entry: Value,
    /// More variables of the fake provider.
    fake: Vec<(&'static str, &'static str)>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            mode: "steer",
            steering: true,
            commands: "",
            entry: json!({}),
            fake: Vec::new(),
        }
    }
}

struct Board {
    store: FileStore,
    /// Stands in for the user's home folder, which no run may write to.
    user_home: tempfile::TempDir,
    home: tempfile::TempDir,
    out: PathBuf,
    server: Running,
    project: ProjectId,
    card: i64,
}

fn human() -> ChangeContext {
    ChangeContext {
        actor: Actor::Human,
        reason: String::new(),
    }
}

impl Board {
    fn start(setup: Setup) -> Board {
        let home = tempfile::tempdir().unwrap();
        let out = home.path().join("out");
        std::fs::create_dir(&out).unwrap();
        let script =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_acp_agent.py");
        let mut entry = json!({
            "id": "example-agent",
            "label": "Example Agent",
            "command": "python3",
            "args": [script, "acp"],
        });
        for (key, value) in setup.entry.as_object().unwrap() {
            entry[key] = value.clone();
        }
        board_core::foundation::database::documents::put_for_test(
            &board_core::foundation::database::documents::database_in(home.path()),
            "providers",
            &serde_json::to_string(&json!([entry])).unwrap(),
        );
        // SAFETY: each test is its own process, and nothing else reads these yet.
        unsafe {
            std::env::set_var("AGBOARD_HOME", home.path());
            std::env::set_var("FAKE_ACP_OUT", &out);
            std::env::set_var("FAKE_ACP_MODE", setup.mode);
            std::env::set_var("FAKE_ACP_STEERING", if setup.steering { "1" } else { "0" });
            std::env::set_var("FAKE_ACP_COMMANDS", setup.commands);
            for (name, value) in &setup.fake {
                std::env::set_var(name, value);
            }
        }
        let user_home = tempfile::tempdir().unwrap();
        // SAFETY: as above.
        unsafe { std::env::set_var("HOME", user_home.path()) };
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let workspace = home.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        store
            .bind_folder(&project, &std::fs::canonicalize(&workspace).unwrap())
            .unwrap();
        let agent = store
            .register_agent(
                &project,
                "Coder",
                board_core::business::store::AgentRoles::NONE,
                Some("external:example-agent"),
                Utc::now(),
            )
            .unwrap();
        let card = store
            .create_task(
                &project,
                NewTask {
                    title: "Work".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\ndo it".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                Utc::now(),
            )
            .unwrap()
            .id;
        store
            .assign_task_agent(
                &project,
                card,
                Some(&agent.id),
                &board_core::system::runs::state::overlay_tasks,
                Utc::now(),
            )
            .unwrap();
        store
            .move_work_task_for_user(&project, card, Column::Doing, human(), Utc::now())
            .unwrap();
        let server = Running::start(home.path());
        Board {
            store,
            user_home,
            home,
            out,
            server,
            project,
            card,
        }
    }

    fn url(&self, tail: &str) -> String {
        format!("/api/projects/{}/{tail}", self.project)
    }

    fn run(&self) -> u16 {
        self.server
            .write(
                "POST",
                &self.url(&format!("tasks/{}/run", self.card)),
                Some("{}"),
            )
            .status
    }

    fn send(&self, text: &str) -> (u16, Value) {
        let reply = self.server.write_multipart(
            "POST",
            &self.url("messages/requests"),
            multipart(
                "b0und",
                &[("text", text), ("targetTaskId", &self.card.to_string())],
                &[],
            ),
            "b0und",
        );
        (
            reply.status,
            serde_json::from_str(&reply.body).unwrap_or(Value::Null),
        )
    }

    fn run_state(&self) -> Value {
        let reply = self
            .server
            .get(&self.url(&format!("tasks/{}/run", self.card)));
        serde_json::from_str(&reply.body).unwrap()
    }

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {what}: run {}, rpc {}, log {}",
                self.run_state(),
                self.read("rpc-1.log"),
                self.board_log(1)
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn rpc(&self, n: u32) -> Vec<Value> {
        self.read(&format!("rpc-{n}.log"))
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.out.join(name)).unwrap_or_default()
    }

    fn board_log(&self, attempt: u32) -> String {
        let path = self
            .home
            .path()
            .join(format!("agboard-logs/attempt-{attempt}.jsonl"));
        std::fs::read_to_string(path).unwrap_or_default()
    }
}

fn methods(lines: &[Value]) -> Vec<String> {
    lines
        .iter()
        .filter_map(|l| l["method"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn a_session_runs_steers_ends_and_resumes_like_any_other_provider() {
    let board = Board::start(Setup::default());
    assert_eq!(board.run(), 202);
    board.wait_for("the first turn", |b| b.out.join("started-1").exists());
    // The child is the registered command with its registered arguments and nothing more.
    assert_eq!(board.read("args-1.txt"), "acp");
    let rpc = board.rpc(1);
    assert_eq!(
        methods(&rpc),
        ["initialize", "session/new", "session/prompt"]
    );
    let prompt = rpc[2]["params"]["prompt"][0]["text"].as_str().unwrap();
    assert!(prompt.contains("do it"), "{prompt}");
    board.wait_for("the session id to be saved", |b| {
        b.run_state()["session"]["nativeId"] == "acp-sess-1"
    });

    let (status, body) = board.send("Use the new API.");
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["request"]["delivery"]["way"], "live", "{body}");
    assert_eq!(board.rpc(1).last().unwrap()["method"], "_session/steering");

    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    assert_eq!(board.run_state()["exitCode"], 0);
    let log = board.board_log(1);
    assert!(
        log.starts_with(r#"{"board":"acp-log","version":1}"#),
        "{log}"
    );

    // A note after the end resumes the saved session with session/resume.
    let (status, body) = board.send("After the end.");
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["request"]["delivery"]["way"], "resume", "{body}");
    board.wait_for("the resumed turn", |b| b.out.join("started-2").exists());
    let rpc = board.rpc(2);
    assert_eq!(
        methods(&rpc),
        ["initialize", "session/resume", "session/prompt"]
    );
    assert_eq!(rpc[1]["params"]["sessionId"], "acp-sess-1");
    // Both notes show in the card's run log: the one steered into the turn and the one that
    // resumed the session.
    let notes = board
        .server
        .logged_notes(&board.url(&format!("tasks/{}/run/log", board.card)));
    let shown: Vec<(&str, &str)> = notes
        .iter()
        .map(|n| (n["text"].as_str().unwrap(), n["noteWay"].as_str().unwrap()))
        .collect();
    assert_eq!(
        shown,
        [("Use the new API.", "live"), ("After the end.", "resume")]
    );
}

#[test]
fn a_permission_outside_the_table_is_denied_and_recorded() {
    let board = Board::start(Setup {
        mode: "perm",
        commands: "cargo test\ngit push --force\ngit status",
        ..Setup::default()
    });
    assert_eq!(board.run(), 202);
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    let answers = board.read("answers-1.log");
    let lines: Vec<&str> = answers.lines().collect();
    assert_eq!(lines.len(), 3, "{answers}");
    assert!(lines[0].starts_with("cargo test =>") && lines[0].contains("allow-once"));
    assert!(lines[1].starts_with("git push --force =>") && lines[1].contains("\"reject\""));
    assert!(lines[2].starts_with("git status =>") && lines[2].contains("allow-once"));
    let run = board.run_state();
    assert!(run.to_string().contains("Bash"), "denied tool: {run}");
    // A run that only met a denial, with no commit or progress record, is not finished.
    assert_eq!(run["exitCode"], 1, "{run}");
    // The board adds no argument that approves anything on its own.
    assert_eq!(board.read("args-1.txt"), "acp");
}

#[test]
fn after_each_denial_the_same_session_goes_on_with_what_is_allowed() {
    // Each turn asks for one command, then ends, as an agent that stops at a denial does.
    let board = Board::start(Setup {
        mode: "turns",
        commands: "node build.js\nmake\ncargo test",
        ..Setup::default()
    });
    assert_eq!(board.run(), 202);
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");

    // The denied commands did not run, and each denial told the agent why.
    let answers = board.read("answers-1.log");
    let lines: Vec<&str> = answers.lines().collect();
    assert_eq!(lines.len(), 3, "{answers}");
    assert!(lines[0].starts_with("node build.js =>") && lines[0].contains("\"reject\""));
    assert!(
        lines[0].contains("not one of the allowed commands"),
        "{answers}"
    );
    assert!(lines[1].starts_with("make =>") && lines[1].contains("\"reject\""));
    assert!(lines[1].contains("`make`"), "{answers}");
    // The allowed command after both denials was approved.
    assert!(lines[2].starts_with("cargo test =>") && lines[2].contains("allow-once"));
    assert!(!lines[2].contains("told:"), "{answers}");

    // All of it happened in one session: one process, one `session/new`, and a turn after
    // each denial that names it.
    assert!(!board.out.join("rpc-2.log").exists());
    let rpc = board.rpc(1);
    assert_eq!(
        methods(&rpc)
            .iter()
            .filter(|m| m.starts_with("session/new"))
            .count(),
        1
    );
    let second = prompt_text(&board, 1, 1);
    assert!(second.contains("`node build.js`"), "{second}");
    assert!(second.contains("in this session"), "{second}");
    let third = prompt_text(&board, 2, 1);
    assert!(third.contains("`make`"), "{third}");
    assert!(!third.contains("node build.js"), "{third}");
    // The turn that met no new denial is not followed by another.
    assert_eq!(
        rpc.iter()
            .filter(|l| l["method"] == "session/prompt")
            .count(),
        3
    );

    // The run log has each denial and each message to the agent.
    let log = board.board_log(1);
    for denied in ["`node build.js`", "`make`"] {
        assert!(
            log.lines()
                .any(|l| l.contains(r#""level":"warning""#) && l.contains(denied)),
            "{log}"
        );
    }
    assert_eq!(
        log.lines()
            .filter(|l| l.contains(r#""level":"info""#) && l.contains("denied some"))
            .count(),
        2,
        "{log}"
    );

    // The work the denials blocked is left undone: the run left no commit or record, so it is
    // not counted as finished, and the card's history names what was denied and why.
    assert_eq!(board.run_state()["exitCode"], 1);
    let card = board.store.task(&board.project, board.card).unwrap();
    assert_eq!(card.task_status, Column::Doing);
    assert!(card.description.contains("`make`"), "{}", card.description);
    assert!(
        card.description.contains("not counted as finished")
            || card.description.contains("完了とは扱いません"),
        "{}",
        card.description
    );
}

#[test]
fn an_argument_that_approves_everything_is_kept_as_written_and_warned_about() {
    let board = Board::start(Setup {
        mode: "quick",
        entry: json!({"args": [
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_acp_agent.py"),
            "acp",
            "--yolo",
        ]}),
        ..Setup::default()
    });
    assert_eq!(board.run(), 202);
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    assert_eq!(board.read("args-1.txt"), "acp\n--yolo");
    let log = board.board_log(1);
    let warning = log
        .lines()
        .find(|l| l.contains(r#""board":"notice""#))
        .unwrap_or_else(|| panic!("no warning in {log}"));
    let warning: Value = serde_json::from_str(warning).unwrap();
    assert_eq!(warning["level"], "warning");
    assert!(warning["text"].as_str().unwrap().contains("--yolo"));
    // The warning follows the marker and comes before the conversation.
    assert!(log.lines().nth(1).unwrap().contains("notice"), "{log}");
}

#[test]
fn authentication_required_fails_the_run_without_a_retry_and_says_to_sign_in() {
    let board = Board::start(Setup {
        mode: "auth",
        ..Setup::default()
    });
    assert_eq!(board.run(), 202);
    board.wait_for("the run to end", |b| {
        b.run_state()["endedAt"].is_i64() && b.board_log(1).contains("sign in")
    });
    assert_ne!(board.run_state()["exitCode"], 0);
    let log = board.board_log(1);
    assert!(log.contains("never signs in for you"), "{log}");
    // The first retry would be due in five seconds: none is made.
    std::thread::sleep(Duration::from_secs(7));
    assert!(!board.out.join("rpc-2.log").exists());
}

#[test]
fn the_registry_decides_how_a_saved_session_is_reopened() {
    // `load` is used although the provider advertises `session/resume`.
    let board = Board::start(Setup {
        mode: "quick",
        entry: json!({"resume": "load"}),
        ..Setup::default()
    });
    assert_eq!(board.run(), 202);
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    board.send("Again.");
    board.wait_for("the second run", |b| b.out.join("rpc-2.log").exists());
    board.wait_for("the second prompt", |b| {
        methods(&b.rpc(2)).contains(&"session/prompt".to_owned())
    });
    assert_eq!(methods(&board.rpc(2))[1], "session/load");
}

#[test]
fn a_provider_that_advertises_only_load_is_loaded() {
    let board = Board::start(Setup {
        mode: "quick",
        fake: vec![("FAKE_ACP_RESUME", "0"), ("FAKE_ACP_LOAD", "1")],
        ..Setup::default()
    });
    assert_eq!(board.run(), 202);
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    board.send("Again.");
    board.wait_for("the second prompt", |b| {
        methods(&b.rpc(2)).contains(&"session/prompt".to_owned())
    });
    assert_eq!(methods(&board.rpc(2))[1], "session/load");
}

#[test]
fn a_provider_registered_with_resume_none_always_starts_a_new_session() {
    let board = Board::start(Setup {
        mode: "quick",
        entry: json!({"resume": "none"}),
        ..Setup::default()
    });
    assert_eq!(board.run(), 202);
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    board.send("Again.");
    board.wait_for("the second prompt", |b| {
        methods(&b.rpc(2)).contains(&"session/prompt".to_owned())
    });
    assert_eq!(methods(&board.rpc(2))[1], "session/new");
}

#[test]
fn without_steering_a_note_for_a_running_turn_waits_for_the_next_turn() {
    let board = Board::start(Setup {
        mode: "slow",
        steering: false,
        ..Setup::default()
    });
    assert_eq!(board.run(), 202);
    board.wait_for("the first turn", |b| b.out.join("started-1").exists());
    board.wait_for("the session id to be saved", |b| {
        b.run_state()["session"]["nativeId"] == "acp-sess-1"
    });
    let (status, body) = board.send("Also check the docs.");
    assert_eq!(status, 201, "{body}");
    board.wait_for("the queued note to be prompted", |b| {
        b.rpc(1)
            .iter()
            .filter(|l| l["method"] == "session/prompt")
            .count()
            == 2
    });
    let rpc = board.rpc(1);
    assert!(!methods(&rpc).contains(&"_session/steering".to_owned()));
    let second = rpc
        .iter()
        .filter(|l| l["method"] == "session/prompt")
        .nth(1)
        .unwrap();
    assert!(
        second["params"]["prompt"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Also check the docs.")
    );
    // The note waited for the next turn, and the run log shows it where it was sent.
    let notes = board
        .server
        .logged_notes(&board.url(&format!("tasks/{}/run/log", board.card)));
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0]["text"], "Also check the docs.");
    assert_eq!(notes[0]["noteWay"], "live");
}

/// The text of the nth prompt the fake provider received.
fn prompt_text(board: &Board, nth: usize, attempt: u32) -> String {
    board
        .rpc(attempt)
        .iter()
        .filter(|l| l["method"] == "session/prompt")
        .nth(nth)
        .unwrap_or_else(|| panic!("no prompt {nth} in {}", board.read("rpc-1.log")))["params"]
        ["prompt"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn every_turn_carries_the_progress_table_and_the_usage_of_runtime_and_nothing_else_is_written() {
    let board = Board::start(Setup {
        mode: "quick",
        ..Setup::default()
    });
    let registry = registry_row(board.home.path());
    assert_eq!(board.run(), 202);
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    let first = prompt_text(&board, 0, 1);
    assert!(first.starts_with("AGBOARD_PROGRESS\n"), "{first}");
    assert!(first.contains("do it"), "{first}");
    assert!(
        first.contains(r#"agboard --project "Alpha" history add"#),
        "{first}"
    );
    assert!(first.contains("message ask") && first.contains("message ack"));

    // The board changes, and a note arrives for the next turn: both reach the provider.
    board
        .store
        .create_task(
            &board.project,
            NewTask {
                title: "Brand new card".into(),
                description:
                    "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n"
                        .into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            Utc::now(),
        )
        .unwrap();
    assert!(!first.contains("Brand new card"));
    let (status, body) = board.send("Mind the edge case.");
    assert_eq!(status, 201, "{body}");
    board.wait_for("the second turn", |b| {
        b.rpc(2).iter().any(|l| l["method"] == "session/prompt")
    });
    let second = prompt_text(&board, 0, 2);
    assert!(second.starts_with("AGBOARD_PROGRESS\n"), "{second}");
    assert!(second.contains("Brand new card"), "{second}");
    assert!(second.contains("Mind the edge case."), "{second}");
    assert!(second.contains("message ack"), "{second}");

    // Nothing was written to the user's home, and the registry is as the user wrote it.
    assert_eq!(
        std::fs::read_dir(board.user_home.path()).unwrap().count(),
        0
    );
    assert_eq!(registry_row(board.home.path()), registry);
    assert_eq!(
        std::fs::read_dir(board.home.path().join("workspace"))
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn a_usage_limit_is_a_wait_with_a_retry_time_and_the_reason_stays_in_the_log() {
    let board = Board::start(Setup {
        mode: "limit",
        fake: vec![("FAKE_ACP_LIMIT", "plain")],
        ..Setup::default()
    });
    let before = Utc::now().timestamp();
    assert_eq!(board.run(), 202);
    board.wait_for("the run to be limited", |b| {
        b.run_state()["state"] == "queued" && b.run_state()["endedAt"].is_i64()
    });
    // The wait is the one of a rate limit, until the time the provider named (an hour away).
    let store = RuntimeStore::open(&board.home.path().join("agboard.db")).unwrap();
    let wait = SchedulerStore::new(store)
        .waiting_reason(WorkId(1))
        .unwrap();
    let (reason, until) = wait.expect("the work item waits");
    assert_eq!(reason, "rate_limited");
    let until = until.expect("with a retry time");
    assert!(
        (before + 3590..=Utc::now().timestamp() + 3610).contains(&until),
        "{until}"
    );
    let log = board.board_log(1);
    assert!(log.contains("Quota exceeded for this account"), "{log}");
    assert!(log.contains("usage limit was reached"), "{log}");
    assert!(log.contains("starts again at"), "{log}");
    // No retry is made before then.
    std::thread::sleep(Duration::from_millis(2500));
    assert!(!board.out.join("rpc-2.log").exists());
}

/// The registry as the database holds it.
fn registry_row(home: &std::path::Path) -> Option<String> {
    board_core::foundation::database::documents::read(
        &board_core::foundation::database::documents::database_in(home),
        "providers",
    )
    .unwrap()
}
