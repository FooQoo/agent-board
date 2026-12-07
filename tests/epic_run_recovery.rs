//! The run of an epic is recovered like the run of a card: a session that ends with the cards'
//! conditions unmet is resumed by the board within bounds, the board asks what to do when it gives
//! up, and the answer acts on the epic. A deleted epic leaves nothing to the epic created later
//! with the same ID. The provider is a stand-in `claude` script on `PATH`; each test runs in its
//! own process, so the environment changes are private.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use board_core::business::store::model::NewEpic;
use board_core::business::store::validate::EpicId;
use board_core::business::store::{AgentRoles, FileStore};
use board_core::domain::{Actor, Assignee, NewTask, ProjectId};
use chrono::Utc;
use common::Running;
use serde_json::{Value, json};

/// A stand-in `claude`: it records its arguments and its first message in numbered files and
/// ends at once, successfully, with the cards undone.
fn write_fake_claude(bin: &Path, out: &Path) {
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
n=$(ls "$OUT" | grep -c '^args-')
n=$((n+1))
printf '%s\n' "$@" > "$OUT/args-$n.txt"
sid=x
prev=
for a in "$@"; do
  case "$prev" in --session-id|--resume) sid="$a" ;; esac
  prev="$a"
done
IFS= read -r first
printf '%s' "$first" > "$OUT/stdin-$n.txt"
echo '{{"type":"system","subtype":"init","session_id":"'"$sid"'"}}'
echo '{{"type":"result","subtype":"success","session_id":"'"$sid"'","result":"ok","permission_denials":[]}}'
cat > /dev/null
"#,
        out = out.display(),
    );
    let path = bin.join("claude");
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}");
}

struct Board {
    _home: tempfile::TempDir,
    out: PathBuf,
    server: Running,
    project: ProjectId,
    store: FileStore,
    cards: Vec<i64>,
}

fn new_epic(store: &FileStore, project: &ProjectId) -> EpicId {
    let epic = EpicId::normalize("RUN").unwrap();
    store
        .create_epic(
            project,
            NewEpic {
                id: "RUN".into(),
                name: "Run it".into(),
                color: None,
                draft: None,
                document: Some("Goal: finish the card.\n".into()),
            },
            Utc::now(),
        )
        .unwrap();
    epic
}

impl Board {
    /// A project in a git repository with an epic of one card and one agent that runs it. The
    /// board waits `delay` seconds before it retries a stopped run by itself.
    fn start(delay: &str) -> Board {
        unsafe { std::env::set_var("AGBOARD_RECOVERY_DELAY_SECS", delay) };
        unsafe { std::env::set_var("AGBOARD_RECOVERY_SWITCH_DELAY_SECS", "0") };
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let repo = home.path().join("workspace");
        std::fs::create_dir(&repo).unwrap();
        let repo = std::fs::canonicalize(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["config", "user.name", "Test"]);
        git(&repo, &["config", "user.email", "test@example.com"]);
        std::fs::write(repo.join("a.txt"), "a\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "first"]);
        store.bind_folder(&project, &repo).unwrap();
        let coder = store
            .register_agent(
                &project,
                "Coder",
                AgentRoles::BOTH,
                Some("claude-code"),
                Utc::now(),
            )
            .unwrap();
        let epic = new_epic(&store, &project);
        let card = store
            .create_task(
                &project,
                NewTask {
                    title: "Card".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It is done.\n    done: false\n---\ndo it".into(),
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
                Some(&coder.id),
                &board_core::system::runs::state::overlay_tasks,
                Utc::now(),
            )
            .unwrap();
        store
            .set_task_epic(&project, card, Some(&epic), Actor::Human, Utc::now())
            .unwrap();
        let out = home.path().join("out");
        let bin = home.path().join("bin");
        std::fs::create_dir(&out).unwrap();
        std::fs::create_dir(&bin).unwrap();
        write_fake_claude(&bin, &out);
        let path = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        unsafe { std::env::set_var("PATH", path) };
        // Our own agent is the board's binary started again.
        unsafe { std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard")) };
        Board {
            server: Running::start(home.path()),
            _home: home,
            out,
            project,
            store,
            cards: vec![card],
        }
    }

    fn url(&self, tail: &str) -> String {
        format!("/api/projects/{}/epics/RUN{tail}", self.project)
    }

    fn run(&self) {
        let reply = self.server.write("POST", &self.url("/run"), Some("{}"));
        assert_eq!(reply.status, 202, "{}", reply.body);
    }

    fn view(&self) -> Value {
        serde_json::from_str(&self.server.get(&self.url("/run")).body).unwrap()
    }

    fn summary(&self) -> Value {
        serde_json::from_str(&self.server.get(&self.url("/run/summary")).body).unwrap()
    }

    fn runs_started(&self) -> usize {
        std::fs::read_dir(&self.out)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("args-"))
            .count()
    }

    fn instruction(&self, n: usize) -> String {
        std::fs::read_to_string(self.out.join(format!("stdin-{n}.txt"))).unwrap_or_default()
    }

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {what}: {} runs={}",
                self.view(),
                self.runs_started()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Waits until the board raised its question for the epic, and returns the question.
    fn wait_for_question(&self) -> board_core::business::decisions::record::QuestionView {
        self.wait_for("the board to raise its question", |b| {
            b.store.question(&b.project, "Q-1").is_ok()
        });
        self.store.question(&self.project, "Q-1").unwrap()
    }

    fn answer(&self, choice: &str) {
        let body = json!({ "answers": [{ "questionId": "Q-1", "choiceId": choice }] }).to_string();
        let path = format!("/api/projects/{}/messages/answers", self.project);
        let reply = self.server.write("POST", &path, Some(&body));
        assert_eq!(reply.status, 200, "{}", reply.body);
    }
}

#[test]
fn an_epic_run_that_ended_unmet_is_resumed_once_then_asks_what_to_do() {
    let board = Board::start("0");
    board.run();
    board.wait_for("the board to resume the run by itself", |b| {
        b.runs_started() == 2
    });
    board.wait_for("the resume's message", |b| !b.instruction(2).is_empty());
    let resumed = board.instruction(2);
    assert!(
        resumed.contains("these acceptance conditions are not met yet"),
        "{resumed}"
    );
    // The bound for a run that ended unmet is one retry: the board asks instead.
    let question = board.wait_for_question();
    assert!(
        question.body.contains("Epic RUN") && question.body.contains("cannot move on by itself"),
        "{}",
        question.body
    );
    let ids: Vec<&str> = question.choices.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids.first(), Some(&"resume-same"), "{ids:?}");
    assert_eq!(ids.last(), Some(&"stop"), "{ids:?}");
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(board.runs_started(), 2, "no third run starts");
    let history: Vec<String> = board
        .store
        .task(&board.project, board.cards[0])
        .unwrap()
        .history
        .into_iter()
        .map(|h| h.reason)
        .collect();
    assert!(
        history.iter().any(|h| h.contains("Retried automatically")),
        "{history:?}"
    );
}

#[test]
fn answering_resume_starts_the_epics_run_again() {
    let board = Board::start("0");
    board.run();
    board.wait_for_question();
    assert_eq!(board.runs_started(), 2);
    board.answer("resume-same");
    board.wait_for("the run to start again", |b| b.runs_started() == 3);
}

#[test]
fn answering_stop_leaves_the_epics_run_stopped() {
    let board = Board::start("0");
    board.run();
    board.wait_for_question();
    board.answer("stop");
    std::thread::sleep(Duration::from_secs(6));
    assert_eq!(board.runs_started(), 2, "nothing resumes the run");
    let view = board.view();
    assert_eq!(view["stop"]["kind"], "person", "{view}");
}

#[test]
fn a_deleted_epic_leaves_its_run_to_no_one() {
    // A long wait keeps the board from resuming the run by itself.
    let board = Board::start("3600");
    board.run();
    board.wait_for("the run to end", |b| b.view()["state"] == "stopped");
    assert_eq!(board.view()["hasRun"], true);
    assert_ne!(board.summary()["state"], "none");
    let epic = EpicId::normalize("RUN").unwrap();
    for card in &board.cards {
        board
            .store
            .set_task_epic(&board.project, *card, None, Actor::Human, Utc::now())
            .unwrap();
    }
    let gone = board.server.write("DELETE", &board.url(""), Some("{}"));
    assert_eq!(gone.status, 204, "{}", gone.body);

    // The epic created again with the same ID starts clean.
    new_epic(&board.store, &board.project);
    for card in &board.cards {
        board
            .store
            .set_task_epic(&board.project, *card, Some(&epic), Actor::Human, Utc::now())
            .unwrap();
    }
    let view = board.view();
    assert_eq!(view["hasRun"], false, "{view}");
    let summary = board.summary();
    assert_eq!(summary["state"], "none", "{summary}");
    assert_eq!(summary["savedSession"], false, "{summary}");
    assert_eq!(
        board.server.get(&board.url("/run/log")).status,
        404,
        "no log of the old epic"
    );
    board.run();
    board.wait_for("the new run", |b| b.runs_started() == 2);
    let args = std::fs::read_to_string(board.out.join("args-2.txt")).unwrap();
    assert!(!args.contains("--resume"), "a new session: {args}");
}

#[test]
fn an_epic_deleted_from_the_command_line_leaves_its_run_to_no_one() {
    let board = Board::start("3600");
    board.run();
    board.wait_for("the run to end", |b| b.view()["state"] == "stopped");
    assert_eq!(board.view()["hasRun"], true);
    for card in &board.cards {
        board
            .store
            .set_task_epic(&board.project, *card, None, Actor::Human, Utc::now())
            .unwrap();
    }
    // `agboard epic rm`, confirmed at a terminal: the server is not asked.
    let ctx = board_core::cli::Context {
        files: FileStore::open(board.store.shared_dir()),
        target: board_core::cli::Target::Existing(board.store.project_by_name("Alpha").unwrap()),
        clock: Box::new(board_core::clock::SystemClock),
        json: false,
        interactive: true,
    };
    let args = board_core::cli::args::EpicIdArgs { id: "RUN".into() };
    let mut yes = std::io::Cursor::new(b"y\n".to_vec());
    board_core::cli::commands::epic::rm_with_io(&ctx, &args, &mut yes, &mut Vec::new()).unwrap();

    // The epic created again with the same ID starts clean, as after a delete on the screen.
    new_epic(&board.store, &board.project);
    let view = board.view();
    assert_eq!(view["hasRun"], false, "{view}");
    assert_eq!(board.summary()["state"], "none");
}

#[test]
fn an_epic_left_with_no_card_of_the_run_ends_its_run() {
    let board = Board::start("3600");
    board.run();
    board.wait_for("the run to end", |b| b.view()["state"] == "stopped");
    // The session ended with the card undone: the run is open, waiting to be resumed.
    let open = |b: &Board| {
        let db = rusqlite::Connection::open(b._home.path().join("agboard.db")).unwrap();
        db.query_row(
            "SELECT COUNT(*) FROM work_items WHERE lane NOT IN ('done', 'canceled')",
            [],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
    };
    assert_eq!(open(&board), 1);
    // Every card leaves the epic's run (a started card cannot go back to the Backlog).
    for card in &board.cards {
        board
            .store
            .set_task_epic(&board.project, *card, None, Actor::Human, Utc::now())
            .unwrap();
    }
    board.wait_for("the run to end", |b| open(b) == 0);
    // Its worktree is still there, so its record, log, and state are kept.
    assert_eq!(board.view()["hasRun"], true);
}
