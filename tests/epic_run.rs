//! The run of an epic: one press of "Run epic" on a card starts one parent session for the epic's cards, in
//! one worktree on one branch. The provider is a stand-in `claude` script on `PATH`. Each test
//! runs in its own process, so the `PATH` change is private.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::business::store::model::NewEpic;
use board_core::business::store::validate::EpicId;
use board_core::domain::{Actor, Assignee, Column, NewTask, ProjectId};
use chrono::Utc;
use common::Running;
use serde_json::{Value, json};

/// Run number `n` (in the order the provider is started) holds while `hold-n` exists until
/// `release-n` appears, then exits with the code in `exit-n` (0 when absent). It records its
/// arguments, its first message, and the folder it ran in.
fn write_fake_claude(bin: &Path, out: &Path, home: &Path) {
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
n=$(ls "$OUT" | grep -c '^args-')
n=$((n+1))
printf '%s\n' "$@" > "$OUT/args-$n.txt"
pwd > "$OUT/cwd-$n.txt"
sid=x
prev=
for a in "$@"; do
  case "$prev" in --session-id|--resume) sid="$a" ;; esac
  prev="$a"
done
IFS= read -r first
printf '%s' "$first" > "$OUT/stdin-$n.txt"
echo '{{"type":"system","subtype":"init","session_id":"'"$sid"'"}}'
if [ -f "$OUT/hold-$n" ]; then
  i=0
  while [ ! -f "$OUT/release-$n" ] && [ $i -lt 300 ]; do sleep 0.1; i=$((i+1)); done
fi
if [ -f "$OUT/act" ]; then
  # Plays the parent and its subagents: one commit for each card, then the card is moved to Done
  # with the real CLI, under the connection the board opened for the epic's agent.
  export AGBOARD_HOME="{home}" AGBOARD_AUTOSTART=0 AGBOARD_OPEN_BROWSER=0 AGBOARD_WATCH=poll
  for id in $(cat "$OUT/act"); do
    echo "$id" >> card-work.txt
    git add -A > /dev/null 2>&1
    git commit -q -m "feat: card $id" > /dev/null 2>&1
    "{agboard}" --project Alpha mv $id doing --actor ai > "$OUT/mv-$id.txt" 2>&1
    "{agboard}" --project Alpha acceptance check $id AC-1 >> "$OUT/mv-$id.txt" 2>&1
    "{agboard}" --project Alpha mv $id done --actor ai >> "$OUT/mv-$id.txt" 2>&1
  done
fi
code=0
[ -f "$OUT/exit-$n" ] && code=$(cat "$OUT/exit-$n")
if [ "$code" = 0 ]; then
echo '{{"type":"result","subtype":"success","session_id":"'"$sid"'","result":"ok","permission_denials":[]}}'
cat > /dev/null
fi
exit "$code"
"#,
        out = out.display(),
        home = home.display(),
        agboard = env!("CARGO_BIN_EXE_agboard"),
    );
    let path = bin.join("claude");
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

struct Board {
    _home: tempfile::TempDir,
    out: PathBuf,
    repo: PathBuf,
    server: Running,
    project: ProjectId,
    store: FileStore,
    agent: String,
    cards: Vec<i64>,
}

impl Board {
    /// A project in a git repository with an epic of three cards in two waves, `[[0], [1, 2]]`.
    fn start() -> Board {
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
                board_core::business::store::AgentRoles::NONE,
                Some("claude-code"),
                Utc::now(),
            )
            .unwrap();
        // The second card starts with another agent; the run gives every card the agent of the
        // first card.
        let other = store
            .register_agent(
                &project,
                "Other",
                board_core::business::store::AgentRoles::NONE,
                Some("claude-code"),
                Utc::now(),
            )
            .unwrap();
        // The agent every new card starts with: the first with the execution role, still
        // without a tool.
        store
            .register_agent(
                &project,
                "Runner",
                board_core::business::store::AgentRoles::BOTH,
                None,
                Utc::now(),
            )
            .unwrap();
        let epic = EpicId::normalize("RUN").unwrap();
        store
            .create_epic(
                &project,
                NewEpic {
                    id: "RUN".into(),
                    name: "Run it".into(),
                    color: None,
                    draft: None,
                    document: Some("Goal: ship the three cards.\n".into()),
                },
                Utc::now(),
            )
            .unwrap();
        let mut cards = Vec::new();
        for index in 0..3 {
            let id = store
                .create_task(
                    &project,
                    NewTask {
                        title: format!("Card {}", index + 1),
                        description: "---\nacceptance:\n  - id: AC-1\n    text: It is done.\n    done: false\n---\ndo it".into(),
                        assignee: Assignee::Ai,
                        actor: Actor::Human,
                        draft: None,
                    },
                    Utc::now(),
                )
                .unwrap()
                .id;
            if index == 1 {
                store
                    .assign_task_agent(
                        &project,
                        id,
                        Some(&other.id),
                        &board_core::system::runs::state::overlay_tasks,
                        Utc::now(),
                    )
                    .unwrap();
            }
            store
                .set_task_epic(&project, id, Some(&epic), Actor::Human, Utc::now())
                .unwrap();
            cards.push(id);
        }
        let waves = vec![vec![cards[0]], vec![cards[1], cards[2]]];
        store
            .set_epic_waves(&project, &epic, &waves, false, Utc::now())
            .unwrap();
        let out = home.path().join("out");
        let bin = home.path().join("bin");
        std::fs::create_dir(&out).unwrap();
        std::fs::create_dir(&bin).unwrap();
        write_fake_claude(&bin, &out, home.path());
        let path = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        unsafe { std::env::set_var("PATH", path) };
        // Our own agent is the board's binary started again.
        unsafe { std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard")) };
        let server = Running::start(home.path());
        Board {
            _home: home,
            out,
            repo,
            server,
            project,
            store,
            agent: coder.id,
            cards,
        }
    }

    fn url(&self, tail: &str) -> String {
        format!("/api/projects/{}/epics/RUN{tail}", self.project)
    }

    fn send(&self, method: &str, tail: &str, body: Value) -> (u16, Value) {
        let reply = self
            .server
            .write(method, &self.url(tail), Some(&body.to_string()));
        (
            reply.status,
            serde_json::from_str(&reply.body).unwrap_or(Value::Null),
        )
    }

    /// Give the first card to the agent with a tool, as a person does on the card; every open
    /// card of the epic follows it.
    fn assign(&self) {
        let path = format!(
            "/api/projects/{}/tasks/{}/agent",
            self.project, self.cards[0]
        );
        let body = json!({ "agentId": self.agent }).to_string();
        let reply = self.server.write("PUT", &path, Some(&body));
        assert_eq!(reply.status, 200, "{}", reply.body);
    }

    fn view(&self) -> Value {
        serde_json::from_str(&self.server.get(&self.url("/run")).body).unwrap()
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

    fn touch(&self, name: &str) {
        std::fs::write(self.out.join(name), "").unwrap();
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
}

impl Drop for Board {
    fn drop(&mut self) {
        for n in 1..10 {
            let _ = std::fs::write(self.out.join(format!("release-{n}")), "");
        }
    }
}

#[test]
fn an_epic_that_no_agent_can_run_cannot_start_and_says_why() {
    // The first card has the first agent with the execution role, which has no tool.
    let board = Board::start();
    let view = board.view();
    assert_eq!(view["state"], "idle");
    assert_eq!(view["stop"]["kind"], "no_agent");
    let (status, body) = board.send("POST", "/run", json!({}));
    assert_eq!(status, 409, "{body}");
    assert!(
        body["error"]["reason"]
            .as_str()
            .unwrap()
            .contains("no tool"),
        "{body}"
    );
    assert_eq!(board.runs_started(), 0);
}

#[test]
fn an_epic_runs_with_the_agent_of_its_cards_and_gives_it_every_card() {
    let board = Board::start();
    // The first agent with the execution role has no tool yet; give it one to run with.
    let runner = board
        .store
        .list_agents(&board.project)
        .unwrap()
        .into_iter()
        .find(|agent| agent.roles.execution && agent.archived_at.is_none())
        .expect("an agent with the execution role");
    board
        .store
        .update_agent(
            &board.project,
            &runner.id,
            None,
            None,
            Some("claude-code"),
            None,
        )
        .unwrap();
    let view = board.view();
    assert_eq!(view["stop"], Value::Null, "{view}");
    // The epic has no agent of its own.
    assert!(view.get("agentId").is_none(), "{view}");
    board.touch("hold-1");
    let (status, body) = board.send("POST", "/run", json!({}));
    assert_eq!(status, 202, "{body}");
    // The agent of the first card took the other cards over.
    for id in &board.cards {
        let card = board.store.task(&board.project, *id).unwrap();
        assert_eq!(card.agent_id.as_deref(), Some(runner.id.as_str()));
    }
}

#[test]
fn one_press_starts_one_session_in_one_worktree_with_every_card_in_order() {
    let board = Board::start();
    board.assign();
    board.touch("hold-1");
    let (status, body) = board.send("POST", "/run", json!({}));
    assert_eq!(status, 202, "{body}");
    assert_eq!(body["state"], "running");
    board.wait_for("the session", |b| b.runs_started() == 1);
    board.wait_for("its first message", |b| b.instruction(1).contains("Card 3"));

    // One session for the whole epic, whose first message holds the epic and the cards in order.
    let brief = board.instruction(1);
    assert!(brief.contains("# Epic RUN: Run it"), "{brief}");
    assert!(brief.contains("Goal: ship the three cards."));
    let at = |text: &str| brief.find(text).unwrap();
    assert!(at("Card 1") < at("Card 2") && at("Card 2") < at("Card 3"));
    // The agent chooses the method: nothing forces a subagent, a commit for each card, or the
    // order beyond the plan; the checkpoints and the end follow the planned results.
    assert!(brief.contains("The method is yours"), "{brief}");
    assert!(!brief.contains("one commit for each card"), "{brief}");
    assert!(
        !brief.contains("Do not do a card's work yourself"),
        "{brief}"
    );
    assert!(!brief.contains("do not skip ahead"), "{brief}");
    assert!(brief.contains("## At each checkpoint"), "{brief}");
    assert!(brief.contains("## How the run ends"), "{brief}");
    // Where the run stands comes from the recorded facts: the cards with their conditions, and the
    // epic's own branch, which has no commits yet.
    assert!(brief.contains("## Where the run stands"), "{brief}");
    for (index, id) in board.cards.iter().enumerate() {
        let line = format!(
            "- #{id} Card {} (Todo): 0 of 1 acceptance conditions checked",
            index + 1
        );
        assert!(brief.contains(&line), "{line} not in {brief}");
    }
    assert!(brief.contains("  - [ ] AC-1: It is done."), "{brief}");
    assert!(brief.contains("Branch `agboard/e1-run-it`"), "{brief}");
    assert!(brief.contains("- Commits since the base: none"), "{brief}");
    assert!(brief.contains("- Uncommitted changes: none"), "{brief}");
    // A first run has no earlier runs to describe.
    assert!(!brief.contains("### The earlier runs"), "{brief}");

    // The epic's agent took the cards over, and the session runs in the epic's one worktree.
    for id in &board.cards {
        let card = board.store.task(&board.project, *id).unwrap();
        assert_eq!(card.agent_id.as_deref(), Some(board.agent.as_str()));
    }
    let cwd = std::fs::read_to_string(board.out.join("cwd-1.txt")).unwrap();
    let list = git(&board.repo, &["worktree", "list", "--porcelain"]);
    assert_eq!(list.matches("worktree ").count(), 2, "{list}");
    assert!(list.contains(cwd.trim()), "{cwd} not in {list}");

    // The run belongs to the epic, not to a card; pressing again starts nothing.
    assert_eq!(board.view()["hasRun"], true);
    let (status, _) = board.send("POST", "/run", json!({}));
    assert_eq!(status, 409);
    // A card of the epic cannot run on its own while the epic's run is going: that run does it.
    let path = format!(
        "/api/projects/{}/tasks/{}/run",
        board.project, board.cards[0]
    );
    let alone = board.server.write("POST", &path, Some("{}"));
    assert_eq!(alone.status, 409, "{}", alone.body);
    assert!(alone.body.contains("epic"), "{}", alone.body);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(board.runs_started(), 1);
}

#[test]
fn a_session_that_ends_early_stops_the_run_and_running_again_continues_it() {
    let board = Board::start();
    board.assign();
    board.send("POST", "/run", json!({}));
    // The stand-in ends at once, with the cards undone.
    board.wait_for("the run to stop", |b| b.view()["state"] == "stopped");
    let view = board.view();
    assert_eq!(view["stop"]["kind"], "ended", "{view}");
    assert_eq!(view["stop"]["taskId"], board.cards[0]);
    assert_eq!(board.runs_started(), 1);

    // Running again continues the same parent session, not a new one.
    board.send("POST", "/run", json!({}));
    board.wait_for("the second run", |b| b.runs_started() == 2);
    let args = std::fs::read_to_string(board.out.join("args-2.txt")).unwrap();
    // The session the first run opened, which our own agent chose with `--session-id`.
    let first_args = std::fs::read_to_string(board.out.join("args-1.txt")).unwrap();
    let first_lines: Vec<&str> = first_args.lines().collect();
    let opened = first_lines
        .iter()
        .position(|l| *l == "--session-id")
        .expect("--session-id");
    assert!(
        args.contains(first_lines[opened + 1]),
        "resumes the saved session: {args}"
    );
    board.wait_for("its message", |b| {
        b.instruction(2).contains("Continue the run of epic RUN")
    });
    // The resume carries the same plan and the progress as it is now; the saved session already
    // holds its earlier runs, so their log is not repeated.
    let resumed = board.instruction(2);
    assert!(resumed.contains("## Where the run stands"), "{resumed}");
    assert!(resumed.contains("Branch `agboard/e1-run-it`"), "{resumed}");
    assert!(!resumed.contains("### The earlier runs"), "{resumed}");
}

#[test]
fn the_run_stays_the_epics_whatever_becomes_of_its_cards() {
    let board = Board::start();
    board.assign();
    // Before it runs, the epic has no run, no log, and nothing to resume.
    assert_eq!(board.view()["hasRun"], false);
    assert_eq!(board.server.get(&board.url("/run/log")).status, 404);
    let before = board.server.get(&board.url("/run/summary"));
    let summary: Value = serde_json::from_str(&before.body).unwrap();
    assert_eq!((before.status, &summary["state"]), (200, &json!("none")));

    let ids: Vec<String> = board.cards.iter().map(i64::to_string).collect();
    std::fs::write(board.out.join("act"), ids.join(" ")).unwrap();
    board.touch("hold-1");
    board.send("POST", "/run", json!({}));
    board.wait_for("the session", |b| b.runs_started() == 1);
    board.wait_for("its folder", |b| {
        std::fs::read_to_string(b.out.join("cwd-1.txt")).is_ok_and(|cwd| cwd.ends_with('\n'))
    });
    let worktree = std::fs::read_to_string(board.out.join("cwd-1.txt")).unwrap();
    // The worktree has the epic's own name, not a card's.
    assert!(worktree.contains("/e1"), "{worktree}");
    let branch = git(
        Path::new(worktree.trim()),
        &["rev-parse", "--abbrev-ref", "HEAD"],
    );
    assert!(branch.trim().starts_with("agboard/e1-"), "{branch}");

    // Every card becomes Done while the run goes on: it is the same run, with a log of its own.
    board.touch("release-1");
    board.wait_for("every card to be done", |b| {
        b.cards
            .iter()
            .all(|id| b.store.task(&b.project, *id).unwrap().task_status == Column::Done)
    });
    assert_eq!(board.view()["hasRun"], true);
    let log = board.server.get(&board.url("/run/log?before=1000000"));
    assert_eq!(log.status, 200, "{}", log.body);
    let summary: Value =
        serde_json::from_str(&board.server.get(&board.url("/run/summary")).body).unwrap();
    assert_ne!(summary["state"], "none", "{summary}");
    assert_eq!(board.runs_started(), 1);
}

#[test]
fn the_old_series_routes_are_gone() {
    let board = Board::start();
    let reply = board.server.get(&board.url("/series"));
    assert_eq!(reply.status, 404);
}

#[test]
fn the_epic_has_no_agent_of_its_own_and_one_card_sets_it_for_all() {
    let board = Board::start();
    let (status, _) = board.send("PUT", "/agent", json!({ "agentId": board.agent }));
    assert!(status == 404 || status == 405, "{status}");
    assert_eq!(board.view()["stop"]["kind"], "no_agent");
    board.assign();
    for id in &board.cards {
        let card = board.store.task(&board.project, *id).unwrap();
        assert_eq!(card.agent_id.as_deref(), Some(board.agent.as_str()));
    }
    let view = board.view();
    assert_eq!(view["stop"], Value::Null, "{view}");
    assert!(view.get("mode").is_none(), "{view}");
}

#[test]
fn every_card_gets_its_commit_on_the_one_branch_and_is_done_before_the_pull_request() {
    let board = Board::start();
    board.assign();
    let ids: Vec<String> = board.cards.iter().map(i64::to_string).collect();
    std::fs::write(board.out.join("act"), ids.join(" ")).unwrap();
    board.send("POST", "/run", json!({}));
    board.wait_for("every card to be done", |b| {
        b.cards
            .iter()
            .all(|id| b.store.task(&b.project, *id).unwrap().task_status == Column::Done)
    });

    // One branch, in the epic's one worktree: one commit for each card, in the order of the epic.
    let worktree = std::fs::read_to_string(board.out.join("cwd-1.txt")).unwrap();
    let log = git(
        Path::new(worktree.trim()),
        &["log", "--format=%s", "main..HEAD"],
    );
    let subjects: Vec<&str> = log.lines().rev().collect();
    let expected: Vec<String> = board
        .cards
        .iter()
        .map(|id| format!("feat: card {id}"))
        .collect();
    assert_eq!(subjects, expected);
    // The board itself pushes and merges nothing: the main branch is untouched.
    assert_eq!(
        git(&board.repo, &["rev-list", "--count", "main"]).trim(),
        "1"
    );
}

#[test]
fn a_note_that_runs_the_epic_again_shows_in_its_log() {
    let board = Board::start();
    board.assign();
    board.send("POST", "/run", json!({}));
    board.wait_for("the run to stop", |b| b.view()["state"] == "stopped");

    // A note with the next run goes into its first message and into the epic's log.
    let (status, body) = board.send("POST", "/run", json!({"note": "Mind the docs."}));
    assert!(status < 300, "{status} {body}");
    board.wait_for("the second run", |b| b.runs_started() == 2);
    board.wait_for("its message", |b| {
        b.instruction(2).contains("Mind the docs.")
    });
    let notes = board.server.logged_notes(&board.url("/run/log"));
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0]["text"], "Mind the docs.");
    assert_eq!(notes[0]["noteWay"], "resume");
}
