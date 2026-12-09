//! Automatic recovery of stopped runs: a run that ended with its conditions unmet is resumed
//! once by the board, and a card whose agent reached its usage limit is handed to another agent
//! in the same worktree. Each recovery is one line in the card's history. The agents are stand-in
//! `claude` and `codex` scripts on `PATH`. Every test of this file wants no wait between the
//! attempts, so the variable is set for the process; each test runs in its own process.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use board_core::business::store::{AgentRoles, FileStore};
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use chrono::Utc;
use common::Running;
use rusqlite::Connection;
use serde_json::Value;

/// A stand-in `claude`: it records its first message in a numbered file and reports a session.
fn claude_script(out: &Path) -> String {
    format!(
        r#"#!/bin/sh
OUT="{out}"
n=$(ls "$OUT"/claude-stdin-*.txt 2>/dev/null | wc -l | tr -d ' ')
IFS= read -r first
printf '%s' "$first" > "$OUT/claude-stdin-$n.txt"
echo '{{"type":"system","subtype":"init","session_id":"claude-session"}}'
echo '{{"type":"result","subtype":"success","session_id":"claude-session","result":"ok","permission_denials":[]}}'
cat > /dev/null
"#,
        out = out.display(),
    )
}

/// A tiny `codex app-server` that records that it started and completes one turn.
fn codex_script(out: &Path) -> String {
    format!(
        r#"#!/bin/sh
OUT="{out}"
pwd > "$OUT/codex-cwd.txt"
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*) echo "{{\"id\":$id,\"result\":{{}}}}";;
    *'"method":"thread/start"'*|*'"method":"thread/resume"'*)
      echo "{{\"id\":$id,\"result\":{{\"thread\":{{\"id\":\"thr-1\"}}}}}}";;
    *'"method":"turn/start"'*)
      echo "{{\"id\":$id,\"result\":{{\"turn\":{{\"id\":\"turn-1\"}}}}}}"
      echo "{{\"method\":\"turn/started\",\"params\":{{\"threadId\":\"thr-1\",\"turn\":{{\"id\":\"turn-1\"}}}}}}"
      echo "{{\"method\":\"turn/completed\",\"params\":{{\"threadId\":\"thr-1\",\"turn\":{{\"id\":\"turn-1\"}}}}}}";;
  esac
done
"#,
        out = out.display(),
    )
}

fn install(bin: &Path, name: &str, script: &str) {
    let path = bin.join(name);
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}");
}

struct Board {
    home: tempfile::TempDir,
    out: PathBuf,
    server: Running,
    project: ProjectId,
    card: i64,
    store: FileStore,
    claude: String,
    codex: Option<String>,
}

impl Board {
    /// A card assigned to a Claude Code agent, and with `with_codex` a second agent that runs
    /// Codex and could take the card over.
    fn start(with_codex: bool) -> Board {
        Board::start_waiting(with_codex, "0")
    }

    /// As `start`, with `delay` seconds before the board retries a stopped run by itself.
    fn start_waiting(with_codex: bool, delay: &str) -> Board {
        unsafe { std::env::set_var("AGBOARD_RECOVERY_DELAY_SECS", delay) };
        unsafe { std::env::set_var("AGBOARD_RECOVERY_SWITCH_DELAY_SECS", "0") };
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let repo = home.path().join("repo");
        std::fs::create_dir(&repo).unwrap();
        std::fs::write(repo.join("README.md"), "hello\n").unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["config", "user.name", "Test"]);
        git(&repo, &["config", "user.email", "test@example.com"]);
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "first"]);
        store
            .bind_folder(&project, &std::fs::canonicalize(&repo).unwrap())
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
        let out = home.path().join("out");
        let bin = home.path().join("bin");
        std::fs::create_dir(&out).unwrap();
        std::fs::create_dir(&bin).unwrap();
        install(&bin, "claude", &claude_script(&out));
        install(&bin, "codex", &codex_script(&out));
        let search = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        unsafe { std::env::set_var("PATH", search) };
        // Our own agent is the binary started again.
        unsafe { std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard")) };
        let register = |name: &str, tool: &str| {
            store
                .register_agent(&project, name, AgentRoles::BOTH, Some(tool), Utc::now())
                .unwrap()
                .id
        };
        let claude = register("Claude coder", "claude-code");
        let codex = with_codex.then(|| register("Codex coder", "codex"));
        store
            .assign_task_agent(
                &project,
                card,
                Some(&claude),
                &board_core::system::runs::state::overlay_tasks,
                Utc::now(),
            )
            .unwrap();
        store
            .move_work_task_for_user(
                &project,
                card,
                Column::Doing,
                ChangeContext {
                    actor: Actor::Human,
                    reason: String::new(),
                },
                Utc::now(),
            )
            .unwrap();
        Board {
            server: Running::start(home.path()),
            home,
            out,
            project,
            card,
            store,
            claude,
            codex,
        }
    }

    fn url(&self) -> String {
        format!("/api/projects/{}/tasks/{}/run", self.project, self.card)
    }

    fn run(&self) {
        let reply = self.server.write("POST", &self.url(), Some("{}"));
        assert_eq!(reply.status, 202, "{}", reply.body);
    }

    /// Starts the card's run from the board page with `body`: the status and the answer.
    fn run_with(&self, body: &str) -> (u16, Value) {
        let reply = self.server.write("POST", &self.url(), Some(body));
        (
            reply.status,
            serde_json::from_str(&reply.body).unwrap_or(Value::Null),
        )
    }

    /// Puts the card in the planned epic `PLAN`, whose run does its cards.
    fn join_planned_epic(&self) {
        use board_core::business::store::model::NewEpic;
        use board_core::business::store::validate::EpicId;
        self.store
            .create_epic(
                &self.project,
                NewEpic {
                    id: "PLAN".into(),
                    name: "Plan".into(),
                    color: None,
                    draft: None,
                    document: None,
                },
                Utc::now(),
            )
            .unwrap();
        self.store
            .set_task_epic(
                &self.project,
                self.card,
                Some(&EpicId::normalize("PLAN").unwrap()),
                Actor::Human,
                Utc::now(),
            )
            .unwrap();
    }

    /// Runs the card of the planned epic alone, as `orchestrate run --force` asks.
    fn run_forced(&self) {
        let (status, body) = self.run_with("{}");
        assert_eq!(status, 409, "{body}");
        assert_eq!(body["error"]["code"], "epic_run_required", "{body}");
        let (status, body) = self.run_with(r#"{"force":true}"#);
        assert_eq!(status, 202, "{body}");
    }

    fn state(&self) -> Value {
        serde_json::from_str(&self.server.get(&self.url()).body).unwrap()
    }

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The first message of the nth start of the stand-in `claude`, as text.
    fn brief(&self, n: usize) -> String {
        let line = std::fs::read_to_string(self.out.join(format!("claude-stdin-{n}.txt")))
            .unwrap_or_default();
        if line.is_empty() {
            return String::new();
        }
        let value: Value = serde_json::from_str(&line).unwrap_or(Value::String(line));
        let mut text = String::new();
        collect_text(&value, &mut text);
        text
    }

    fn history(&self) -> Vec<String> {
        self.store
            .task(&self.project, self.card)
            .unwrap()
            .history
            .into_iter()
            .map(|h| h.reason)
            .collect()
    }

    /// Makes the latest run wait for the end of a usage limit, as a provider's refusal does.
    fn hit_the_usage_limit(&self) {
        let conn = Connection::open(self.home.path().join("agboard.db")).unwrap();
        conn.busy_timeout(Duration::from_secs(10)).unwrap();
        conn.execute(
            "UPDATE work_items SET lane = 'doing', phase = 'ready'
             WHERE id = (SELECT MAX(work_id) FROM board_runs)",
            [],
        )
        .unwrap();
        conn.execute(
            "UPDATE scheduler_work SET waiting_reason = 'rate_limited', retry_at = 4000000000
             WHERE work_id = (SELECT MAX(work_id) FROM board_runs)",
            [],
        )
        .unwrap();
    }
}

fn collect_text(value: &Value, out: &mut String) {
    match value {
        Value::String(s) => {
            out.push_str(s);
            out.push('\n');
        }
        Value::Array(items) => items.iter().for_each(|v| collect_text(v, out)),
        Value::Object(map) => map.values().for_each(|v| collect_text(v, out)),
        _ => {}
    }
}

#[test]
fn a_run_that_ended_with_unmet_conditions_is_resumed_once_by_the_board() {
    let board = Board::start(false);
    board.run();
    board.wait_for("the board to resume the run by itself", |b| {
        !b.brief(1).is_empty()
    });
    let brief = board.brief(1);
    assert!(
        brief.contains("these acceptance conditions are not met yet"),
        "{brief}"
    );
    board.wait_for("the second run to end", |b| b.state()["state"] == "ended");
    // One retry is the bound for a run that ended with its conditions unmet.
    std::thread::sleep(Duration::from_secs(6));
    assert!(board.brief(2).is_empty(), "no third run starts");
    let retried: Vec<String> = board
        .history()
        .into_iter()
        .filter(|h| h.contains("Retried automatically"))
        .collect();
    assert_eq!(retried.len(), 1, "{retried:?}");
    assert!(retried[0].contains("attempt 1 of 1"), "{retried:?}");
}

#[test]
fn a_usage_limit_hands_the_card_to_another_agent_in_one_history_line() {
    // The board does not retry the run that ended unmet within the test, so the limit is the
    // only thing it acts on.
    let board = Board::start_waiting(true, "3600");
    board.run();
    board.wait_for("the first run to end", |b| {
        !b.brief(0).is_empty() && b.state()["state"] == "ended"
    });
    let first_work = board.state()["workId"].as_i64().unwrap();
    board.hit_the_usage_limit();
    board.wait_for("the card to be handed over", |b| {
        b.out.join("codex-cwd.txt").exists()
    });
    assert_ne!(board.state()["workId"].as_i64().unwrap(), first_work);
    let history = board.history();
    let handed: Vec<&String> = history
        .iter()
        .filter(|h| h.contains("reached its usage limit"))
        .collect();
    assert_eq!(handed.len(), 1, "{history:?}");
    assert!(
        handed[0].contains("Claude coder") && handed[0].contains("Codex coder"),
        "{handed:?}"
    );
    assert!(
        !history
            .iter()
            .any(|h| h.contains("Changed the agent from Claude coder")),
        "the card keeps its agent: {history:?}"
    );
    assert_eq!(
        board
            .store
            .task(&board.project, board.card)
            .unwrap()
            .agent_id
            .as_deref(),
        Some(board.claude.as_str())
    );
    assert!(board.codex.is_some());
}

#[test]
fn the_switch_turns_the_automatic_recovery_off() {
    unsafe { std::env::set_var("AGBOARD_AUTO_RECOVERY", "0") };
    let board = Board::start(false);
    board.run();
    board.wait_for("the first run to end", |b| {
        !b.brief(0).is_empty() && b.state()["state"] == "ended"
    });
    std::thread::sleep(Duration::from_secs(6));
    assert!(board.brief(1).is_empty(), "the board resumed nothing");
    assert!(
        !board
            .history()
            .iter()
            .any(|h| h.contains("Retried automatically")),
        "{:?}",
        board.history()
    );
}

#[test]
fn a_usage_limit_with_no_other_agent_is_waited_out() {
    let board = Board::start_waiting(false, "3600");
    board.run();
    board.wait_for("the first run to end", |b| {
        !b.brief(0).is_empty() && b.state()["state"] == "ended"
    });
    let work = board.state()["workId"].as_i64().unwrap();
    board.hit_the_usage_limit();
    std::thread::sleep(Duration::from_secs(6));
    assert_eq!(
        board.state()["workId"].as_i64().unwrap(),
        work,
        "no new run"
    );
    assert!(
        !board
            .history()
            .iter()
            .any(|h| h.contains("reached its usage limit")),
        "{:?}",
        board.history()
    );
}

impl Board {
    /// Waits until the board raised its question for the card, and returns the question.
    fn wait_for_question(&self) -> board_core::business::decisions::record::QuestionView {
        self.wait_for("the board to raise its question", |b| {
            b.store.question(&b.project, "Q-1").is_ok()
        });
        self.store.question(&self.project, "Q-1").unwrap()
    }

    fn answer(&self, choice: &str) {
        let body = serde_json::json!({
            "answers": [{ "questionId": "Q-1", "choiceId": choice }]
        })
        .to_string();
        let path = format!("/api/projects/{}/messages/answers", self.project);
        let reply = self.server.write("POST", &path, Some(&body));
        assert_eq!(reply.status, 200, "{}", reply.body);
    }
}

#[test]
fn a_run_that_keeps_ending_unmet_becomes_a_question_with_actions() {
    let board = Board::start(true);
    board.run();
    let question = board.wait_for_question();
    assert!(
        question.body.contains("cannot move on by itself"),
        "{}",
        question.body
    );
    assert!(
        question.body.contains("AC-1: It works."),
        "{}",
        question.body
    );
    let ids: Vec<&str> = question.choices.iter().map(|c| c.id.as_str()).collect();
    let codex = board.codex.clone().unwrap();
    assert_eq!(
        ids,
        vec![
            "resume-same".to_owned(),
            format!("resume-{codex}"),
            "stop".to_owned()
        ]
    );
    // No further automatic run starts while the question is open.
    std::thread::sleep(Duration::from_secs(4));
    assert!(board.brief(2).is_empty(), "no third run starts");
}

#[test]
fn answering_resume_with_another_agent_starts_the_run_with_it() {
    let board = Board::start(true);
    board.run();
    let question = board.wait_for_question();
    let other = question
        .choices
        .iter()
        .find(|c| c.id.starts_with("resume-A-"))
        .unwrap()
        .id
        .clone();
    board.answer(&other);
    board.wait_for("the other agent to start", |b| {
        b.out.join("codex-cwd.txt").exists()
    });
    let closed = board.store.question(&board.project, "Q-1").unwrap();
    assert!(closed.reply.is_some(), "the question is answered");
}

#[test]
fn answering_stop_leaves_the_run_stopped() {
    let board = Board::start(true);
    board.run();
    board.wait_for_question();
    // The answer comes after the window the ledger keeps attempts for: a question held in sleep
    // mode is answered hours later, and "Stop here" still finds its card.
    board_core::system::store::RuntimeStore::open(&board.home.path().join("agboard.db"))
        .unwrap()
        .expire_recovery(i64::MAX)
        .unwrap();
    board.answer("stop");
    std::thread::sleep(Duration::from_secs(6));
    assert!(board.brief(2).is_empty(), "nothing resumes the run");
    assert!(!board.out.join("codex-cwd.txt").exists());
    assert_eq!(board.state()["stopped"], true, "{}", board.state());
}

impl Board {
    /// The IDs of the questions the board raised for the card, in order.
    fn questions(&self) -> Vec<String> {
        (1..=9)
            .map(|n| format!("Q-{n}"))
            .filter(|id| self.store.question(&self.project, id).is_ok())
            .collect()
    }

    /// Records the answer as the board page's request does, but without the action that follows
    /// it: the moment between the two, which a busy board can make last seconds.
    fn record_answer_only(&self, choice: &str) {
        use board_core::business::decisions::AnswerItem;
        use board_core::business::decisions::record::AnswerVia;
        self.store
            .answer_questions(
                &self.project,
                vec![AnswerItem {
                    question_id: "Q-1".into(),
                    choice_id: Some(choice.into()),
                    text: None,
                    images: Vec::new(),
                }],
                AnswerVia::Ui,
                Utc::now(),
            )
            .unwrap();
    }
}

#[test]
fn an_answer_whose_action_is_late_raises_no_second_question_and_acts_once() {
    // The sweep acts on an answer whose action has not run after three seconds.
    unsafe { std::env::set_var("AGBOARD_RECOVERY_ANSWER_GRACE_SECS", "3") };
    let board = Board::start(false);
    board.run();
    board.wait_for_question();
    assert!(board.brief(2).is_empty());
    // The answer is saved, and the run is not resumed yet. The sweeps that run meanwhile see the
    // same stop with an answered question, and raise no second one.
    board.record_answer_only("resume-same");
    std::thread::sleep(Duration::from_millis(2_500));
    assert_eq!(board.questions(), vec!["Q-1"], "{:?}", board.history());
    assert!(board.brief(2).is_empty(), "nothing resumed the run yet");
    // The action never came, so the sweep runs it: the run resumes once.
    board.wait_for("the sweep to resume the run", |b| !b.brief(2).is_empty());
    assert_eq!(board.questions(), vec!["Q-1"], "{:?}", board.history());
    // The action ran once: a second start would have been refused and said so.
    let history = board.history();
    assert!(
        !history.iter().any(|h| h.contains("could not be resumed")),
        "{history:?}"
    );
}

#[test]
fn a_stop_after_the_answered_resume_raises_a_new_question() {
    let board = Board::start(false);
    board.run();
    board.wait_for_question();
    board.answer("resume-same");
    board.wait_for("the person's resume", |b| !b.brief(2).is_empty());
    // The resumed run ends with its condition unmet again: that is a new stop, which the board
    // retries once, and then asks about again.
    board.wait_for("the question about the new stop", |b| {
        b.store.question(&b.project, "Q-2").is_ok()
    });
    assert!(!board.brief(3).is_empty(), "the board retried the new stop");
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(board.questions(), vec!["Q-1", "Q-2"]);
    assert!(board.brief(4).is_empty(), "nothing runs while Q-2 is open");
}

#[test]
fn a_run_of_a_planned_epics_card_started_alone_with_force_is_resumed_by_the_board() {
    let board = Board::start(false);
    board.join_planned_epic();
    board.run_forced();
    // The board page reads the run as one a person had started alone.
    assert_eq!(board.state()["forced"], true, "{}", board.state());
    board.wait_for("the board to resume the forced run by itself", |b| {
        !b.brief(1).is_empty()
    });
    let brief = board.brief(1);
    assert!(
        brief.contains("these acceptance conditions are not met yet"),
        "{brief}"
    );
    board.wait_for("the second run to end", |b| b.state()["state"] == "ended");
    let retried = board
        .history()
        .into_iter()
        .filter(|h| h.contains("Retried automatically"))
        .count();
    assert_eq!(retried, 1);
}

#[test]
fn a_planned_epics_card_whose_run_was_not_forced_is_not_recovered_alone() {
    // The board waits a moment before it retries, so the card joins the epic first.
    let board = Board::start_waiting(false, "3");
    board.run();
    board.join_planned_epic();
    board.wait_for("the run to end", |b| b.state()["state"] == "ended");
    assert_eq!(board.state()["forced"], false, "{}", board.state());
    std::thread::sleep(Duration::from_secs(8));
    assert!(board.brief(1).is_empty(), "no run of the card alone starts");
    // A person's start from the board page is refused too, and names the epic.
    let (status, body) = board.run_with("{}");
    assert_eq!(status, 409, "{body}");
    assert_eq!(body["error"]["code"], "epic_run_required", "{body}");
    assert_eq!(body["epicId"], "PLAN", "{body}");
}

#[test]
fn answering_resume_continues_a_forced_run_of_a_planned_epics_card() {
    let board = Board::start(true);
    board.join_planned_epic();
    board.run_forced();
    let question = board.wait_for_question();
    let other = question
        .choices
        .iter()
        .find(|c| c.id.starts_with("resume-A-"))
        .unwrap()
        .id
        .clone();
    board.answer(&other);
    board.wait_for("the other agent to continue the forced run", |b| {
        b.out.join("codex-cwd.txt").exists()
    });
}
