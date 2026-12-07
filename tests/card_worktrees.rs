//! Cards of a git project run in worktrees of their own, so they run side by side. The provider
//! is a stand-in `claude` script on `PATH` that records where it ran and can be held and
//! released per run. Each test runs in its own process, so the `PATH` change is private.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, NewTask, ProjectId};
use board_core::system::worktree::State;
use board_core::system::{store::RuntimeStore, worktree::folders};
use chrono::Utc;
use common::Running;

/// Run number `n` records its directory, then holds while `hold-n` exists until `release-n`
/// appears.
fn write_fake_claude(bin: &Path, out: &Path) {
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
n=1
while ! mkdir "$OUT/slot-$n" 2>/dev/null; do n=$((n+1)); done
pwd -P > "$OUT/cwd-$n"
printf '%s\n' "$@" > "$OUT/args-$n.txt"
sid=x
prev=
for a in "$@"; do
  case "$prev" in --session-id|--resume) sid="$a" ;; esac
  prev="$a"
done
IFS= read -r first
echo '{{"type":"system","subtype":"init","session_id":"'"$sid"'"}}'
i=0
while [ ! -f "$OUT/release-$n" ] && [ $i -lt 300 ]; do sleep 0.1; i=$((i+1)); done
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
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

struct Board {
    home: tempfile::TempDir,
    out: PathBuf,
    repo: PathBuf,
    server: Running,
    project: ProjectId,
    store: FileStore,
    cards: Vec<i64>,
}

impl Board {
    fn start(is_git: bool, sessions: u32) -> Board {
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let repo = home.path().join("workspace");
        std::fs::create_dir(&repo).unwrap();
        let repo = std::fs::canonicalize(&repo).unwrap();
        if is_git {
            git(&repo, &["init", "-q", "-b", "main"]);
            git(&repo, &["config", "user.name", "Test"]);
            git(&repo, &["config", "user.email", "test@example.com"]);
            std::fs::write(repo.join("a.txt"), "a\n").unwrap();
            git(&repo, &["add", "."]);
            git(&repo, &["commit", "-q", "-m", "first"]);
        }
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
        let mut cards = Vec::new();
        for index in 0..2 {
            let id = store
                .create_task(
                    &project,
                    NewTask {
                        title: format!("Card {}", index + 1),
                        description: "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\ndo it".into(),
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
                    id,
                    Some(&coder.id),
                    &board_core::system::runs::state::overlay_tasks,
                    Utc::now(),
                )
                .unwrap();
            cards.push(id);
        }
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
        store
            .update_agent(
                &project,
                &coder.id,
                None,
                None,
                None,
                std::num::NonZeroU32::new(sessions),
            )
            .unwrap();
        let server = Running::start(home.path());
        Board {
            home,
            out,
            repo,
            server,
            project,
            store,
            cards,
        }
    }

    fn run(&self, card: usize) -> common::Reply {
        let url = format!(
            "/api/projects/{}/tasks/{}/run",
            self.project, self.cards[card]
        );
        self.server.write("POST", &url, Some("{}"))
    }

    fn cwd(&self, n: usize) -> Option<PathBuf> {
        std::fs::read_to_string(self.out.join(format!("cwd-{n}")))
            .ok()
            .map(|text| PathBuf::from(text.trim()))
    }

    fn release(&self, n: usize) {
        std::fs::write(self.out.join(format!("release-{n}")), "").unwrap();
    }

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn run_state(&self, card: usize) -> String {
        let url = format!(
            "/api/projects/{}/tasks/{}/run",
            self.project, self.cards[card]
        );
        self.server.get(&url).json()["state"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
}

#[test]
fn two_cards_of_a_git_project_run_in_their_own_worktrees_at_once() {
    let board = Board::start(true, 2);
    assert_eq!(board.run(0).status, 202);
    assert_eq!(board.run(1).status, 202);
    board.wait_for("both runs to start", |b| {
        b.cwd(1).is_some() && b.cwd(2).is_some()
    });
    let (first, second) = (board.cwd(1).unwrap(), board.cwd(2).unwrap());
    assert_ne!(first, second);
    let runtime_store = RuntimeStore::open(&board.home.path().join("agboard.db")).unwrap();
    let project = board.project.as_str();
    for card in &board.cards {
        let row = runtime_store.worktree_of(project, *card).unwrap().unwrap();
        assert_eq!(row.state, State::InUse);
        assert_eq!(row.branch, format!("agboard/t{card}-card-{}", card));
    }
    let root = board.home.path().canonicalize().unwrap().join("worktrees");
    for cwd in [&first, &second] {
        assert!(cwd.starts_with(&root), "{cwd:?}");
        assert!(cwd.join("a.txt").is_file());
        assert_ne!(cwd, &board.repo);
    }
    assert!(
        first.ends_with(format!("t{}", board.cards[0]))
            || second.ends_with(format!("t{}", board.cards[0]))
    );
    // The agent's own commands resolve the project from inside a worktree, and a worktree is
    // never taken for the project's folder. The worktree is not written to `bindings.json`: its
    // row in `agboard.db` is what binds it.
    let resolved = folders::resolve_binding(&board.store, &first)
        .unwrap()
        .unwrap();
    assert_eq!(resolved.project.id, board.project);
    assert_eq!(resolved.bound_root, first);
    assert!(
        board
            .store
            .bindings()
            .unwrap()
            .iter()
            .all(|b| !b.folder.starts_with(&root))
    );
    let listed = Command::new(env!("CARGO_BIN_EXE_agboard"))
        .env("AGBOARD_AUTOSTART", "0")
        .env("AGBOARD_OPEN_BROWSER", "0")
        .env("AGBOARD_HOME", board.home.path())
        .env_remove("AGBOARD_CONNECTION_SECRET")
        .current_dir(&first)
        .args(["progress"])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&listed.stdout);
    assert!(
        listed.status.success() && stdout.contains("Card 1"),
        "{stdout}{}",
        String::from_utf8_lossy(&listed.stderr)
    );
    let (_, workspace) =
        board_core::business::store::bindings::resolve_project(&board.store, &board.project)
            .unwrap();
    assert_eq!(workspace, board.repo);
    board.release(1);
    board.release(2);
    board.wait_for("both runs to end", |b| {
        b.run_state(0) == "ended" && b.run_state(1) == "ended"
    });
    for card in &board.cards {
        let row = runtime_store.worktree_of(project, *card).unwrap().unwrap();
        assert_eq!(row.state, State::Ready);
    }
    // A new run of the same card goes back to the same worktree.
    assert_eq!(board.run(0).status, 202);
    board.wait_for("the third run to start", |b| b.cwd(3).is_some());
    let again = board.cwd(3).unwrap();
    assert!(again == first || again == second);
    board.release(3);
}

#[test]
fn a_card_waits_for_its_agents_slot_and_shows_the_limit() {
    let board = Board::start(true, 1);
    assert_eq!(board.run(0).status, 202);
    board.wait_for("the first run to start", |b| b.cwd(1).is_some());

    assert_eq!(board.run(1).status, 202);
    let url = format!(
        "/api/projects/{}/tasks/{}/run",
        board.project, board.cards[1]
    );
    let queued = board.server.get(&url).json();
    assert_eq!(queued["state"], "queued");
    assert_eq!(
        queued["agentLimit"],
        serde_json::json!({"name":"Coder","limit":1})
    );

    board.release(1);
    board.wait_for("the next run to start", |b| b.cwd(2).is_some());
    assert!(board.server.get(&url).json().get("agentLimit").is_none());
    board.release(2);
}

#[test]
fn a_folder_that_is_not_a_git_repository_keeps_one_run_at_a_time() {
    let board = Board::start(false, 2);
    assert_eq!(board.run(0).status, 202);
    board.wait_for("the run to start", |b| b.cwd(1).is_some());
    assert_eq!(board.cwd(1).unwrap(), board.repo);
    // The second card waits for the folder: it is accepted and shows as queued.
    assert_eq!(board.run(1).status, 202);
    assert_eq!(board.run_state(1), "queued");
    assert!(board.cwd(2).is_none());
    board.release(1);
    board.wait_for("the queued run to start", |b| b.cwd(2).is_some());
    board.release(2);
}

#[test]
fn a_person_removes_a_worktree_after_seeing_what_it_would_lose() {
    let board = Board::start(true, 2);
    assert_eq!(board.run(0).status, 202);
    board.wait_for("the run to start", |b| b.cwd(1).is_some());
    let cwd = board.cwd(1).unwrap();
    let card = board.cards[0];
    let base = format!("/api/projects/{}/tasks/{card}/worktree", board.project);
    // A worktree a run holds is not removed.
    let busy = board
        .server
        .write("POST", &format!("{base}/remove"), Some("{}"));
    assert_eq!(busy.status, 409, "{}", busy.body);
    board.release(1);
    board.wait_for("the run to end", |b| b.run_state(0) == "ended");
    std::fs::write(cwd.join("scratch.txt"), "x").unwrap();
    let shown = board.server.get(&base).json();
    assert_eq!(shown["worktree"]["state"], "ready");
    assert_eq!(shown["inspection"]["changes"][0], "?? scratch.txt");
    let listed = board.server.get("/api/runtime/worktrees").json();
    assert_eq!(listed["worktrees"].as_array().unwrap().len(), 1);
    // Without the person's agreement the uncommitted file keeps the worktree.
    let refused = board
        .server
        .write("POST", &format!("{base}/remove"), Some("{}"));
    assert_eq!(refused.status, 409, "{}", refused.body);
    assert!(refused.body.contains("uncommitted"), "{}", refused.body);
    assert!(cwd.join("scratch.txt").is_file());
    let removed = board.server.write(
        "POST",
        &format!("{base}/remove"),
        Some(r#"{"discardChanges":true}"#),
    );
    assert_eq!(removed.status, 200, "{}", removed.body);
    assert!(!cwd.exists());
    assert!(
        folders::worktree_bindings(board.store.shared_dir())
            .iter()
            .all(|b| b.folder != cwd)
    );
    assert_eq!(
        board.server.get(&base).json()["worktree"]["state"],
        "removed"
    );
}

#[test]
fn a_setup_command_runs_before_the_card_and_a_full_limit_makes_the_next_card_wait() {
    let board = Board::start(true, 2);
    let settings = format!("/api/projects/{}/worktree-settings", board.project);
    let body = r#"{"setupCommand":"echo installed > installed.txt; echo setup says hi","setupTimeoutSeconds":60,"seedPaths":[]}"#;
    assert_eq!(board.server.write("PUT", &settings, Some(body)).status, 200);
    // By default there is no limit.
    let unset = board.server.get("/api/runtime/worktree-settings");
    assert!(unset.json()["maxWorktrees"].is_null(), "{}", unset.body);
    assert!(
        unset.json()["effectiveMaxWorktrees"].is_null(),
        "{}",
        unset.body
    );
    let limit = board.server.write(
        "PUT",
        "/api/runtime/worktree-settings",
        Some(r#"{"maxWorktrees":1}"#),
    );
    assert_eq!(limit.status, 200, "{}", limit.body);
    assert_eq!(limit.json()["effectiveMaxWorktrees"], 1);
    assert_eq!(board.run(0).status, 202);
    board.wait_for("the run to start", |b| b.cwd(1).is_some());
    let cwd = board.cwd(1).unwrap();
    assert_eq!(
        std::fs::read_to_string(cwd.join("installed.txt"))
            .unwrap()
            .trim(),
        "installed"
    );
    // The limit is reached: the second card is told why it waits, and gets no worktree.
    let second = board.run(1);
    assert_eq!(second.status, 409, "{}", second.body);
    assert!(
        second.body.contains("Waiting for a worktree"),
        "{}",
        second.body
    );
    board.release(1);
    board.wait_for("the run to end", |b| b.run_state(0) == "ended");
    // The output of the setup is the first thing in the card's run log.
    let log = board.server.get(&format!(
        "/api/projects/{}/tasks/{}/run/log",
        board.project, board.cards[0]
    ));
    assert!(log.body.contains("setup says hi"), "{}", log.body);
    assert!(log.body.contains("Worktree setup"), "{}", log.body);
    // The heading the board adds follows the saved language; the command's output keeps its text.
    let saved = board
        .server
        .write("PUT", "/api/preferences", Some(r#"{"locale":"ja"}"#));
    assert_eq!(saved.status, 200, "{}", saved.body);
    let log = board.server.get(&format!(
        "/api/projects/{}/tasks/{}/run/log",
        board.project, board.cards[0]
    ));
    assert!(log.body.contains("worktree の準備"), "{}", log.body);
    assert!(log.body.contains("setup says hi"), "{}", log.body);
}
