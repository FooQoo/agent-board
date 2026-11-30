//! The series of an epic: one press starts its Todo cards one after another in wave order. The
//! provider is a stand-in `claude` script on `PATH` that can be held and released per run and
//! exits with a chosen code. Each test runs in its own process, so the `PATH` change is private.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::Utc;
use common::Running;
use remote_agent_project::domain::{Actor, Assignee, Column, NewTask, ProjectId};
use remote_agent_project::file_store::FileStore;
use remote_agent_project::file_store::model::NewEpic;
use remote_agent_project::file_store::validate::EpicId;
use serde_json::Value;

/// Run number `n` (in the order the provider is started) holds while `hold-n` exists until
/// `release-n` appears, then exits with the code in `exit-n` (0 when absent).
fn write_fake_claude(bin: &Path, out: &Path) {
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
n=$(ls "$OUT" | grep -c '^args-')
n=$((n+1))
printf '%s\n' "$@" > "$OUT/args-$n.txt"
IFS= read -r first
printf '%s' "$first" > "$OUT/stdin-$n.txt"
echo '{{"type":"system","subtype":"init","session_id":"stand-in-'$n'"}}'
if [ -f "$OUT/hold-$n" ]; then
  i=0
  while [ ! -f "$OUT/release-$n" ] && [ $i -lt 300 ]; do sleep 0.1; i=$((i+1)); done
fi
code=0
[ -f "$OUT/exit-$n" ] && code=$(cat "$OUT/exit-$n")
exit "$code"
"#,
        out = out.display(),
    );
    let path = bin.join("claude");
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Board {
    home: tempfile::TempDir,
    out: PathBuf,
    server: Option<Running>,
    project: ProjectId,
    store: FileStore,
    cards: Vec<i64>,
}

impl Board {
    /// A project with one epic whose cards are the given waves; the card at `no_tool` has an
    /// agent without a tool.
    fn start(waves: &[&[usize]], card_count: usize, no_tool: Option<usize>) -> Board {
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let workspace = home.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        store
            .bind_folder(&project, &std::fs::canonicalize(&workspace).unwrap())
            .unwrap();
        let coder = store
            .register_agent(&project, "Coder", "", Some("claude-code"), Utc::now())
            .unwrap();
        let toolless = store
            .register_agent(&project, "Toolless", "", None, Utc::now())
            .unwrap();
        let epic = EpicId::normalize("SER").unwrap();
        store
            .create_epic(
                &project,
                NewEpic {
                    id: "SER".into(),
                    name: "Series".into(),
                    color: None,
                    draft: None,
                    document: None,
                },
                Utc::now(),
            )
            .unwrap();
        let mut cards = Vec::new();
        for index in 0..card_count {
            let id = store
                .create_task(
                    &project,
                    NewTask {
                        title: format!("Card {}", index + 1),
                        description: "do it".into(),
                        assignee: Assignee::Ai,
                        actor: Actor::Human,
                        draft: None,
                    },
                    Utc::now(),
                )
                .unwrap()
                .id;
            let agent = if no_tool == Some(index) {
                &toolless
            } else {
                &coder
            };
            store
                .assign_task_agent(&project, id, Some(&agent.id), Utc::now())
                .unwrap();
            store
                .set_task_epic(&project, id, Some(&epic), Actor::Human, Utc::now())
                .unwrap();
            cards.push(id);
        }
        let ids: Vec<Vec<i64>> = waves
            .iter()
            .map(|wave| wave.iter().map(|i| cards[*i]).collect())
            .collect();
        store
            .set_epic_waves(&project, &epic, &ids, false, Utc::now())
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
        let server = Some(Running::start(home.path()));
        Board {
            home,
            out,
            server,
            project,
            store,
            cards,
        }
    }

    fn server(&self) -> &Running {
        self.server.as_ref().expect("the server is running")
    }

    fn restart(&mut self) {
        self.server.take().unwrap().stop();
        self.server = Some(Running::start(self.home.path()));
    }

    fn url(&self, tail: &str) -> String {
        format!("/api/projects/{}/epics/SER/series{tail}", self.project)
    }

    fn post(&self, tail: &str) -> Value {
        let reply = self.server().write("POST", &self.url(tail), Some("{}"));
        assert_eq!(reply.status, 200, "{}", reply.body);
        serde_json::from_str(&reply.body).unwrap()
    }

    fn series(&self) -> Value {
        let reply = self.server().get(&self.url(""));
        serde_json::from_str(&reply.body).unwrap()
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

    fn touch(&self, name: &str, text: &str) {
        std::fs::write(self.out.join(name), text).unwrap();
    }

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {what}: {} runs={}",
                self.series(),
                self.runs_started()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn wait_stopped(&self) -> Value {
        self.wait_for("the series to stop", |b| b.series()["state"] == "stopped");
        self.series()
    }

    fn lane(&self, index: usize) -> Column {
        self.store
            .task(&self.project, self.cards[index])
            .unwrap()
            .task_status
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
fn a_press_runs_the_cards_in_wave_order_and_ends_with_nothing_left() {
    let board = Board::start(&[&[0], &[1]], 2, None);
    board.touch("hold-1", "");
    let started = board.post("/start");
    assert_eq!(started["state"], "running");
    board.wait_for("the first run", |b| b.runs_started() == 1);
    board.wait_for("the first instruction", |b| {
        b.instruction(1).contains("Card")
    });
    assert!(board.instruction(1).contains("Card 1"), "first card first");

    // The second card waits while the first runs.
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(board.runs_started(), 1);
    assert_eq!(board.series()["activeTaskIds"][0], board.cards[0]);

    board.touch("release-1", "");
    board.wait_for("the second run", |b| b.runs_started() == 2);
    board.wait_for("the second instruction", |b| {
        b.instruction(2).contains("Card")
    });
    assert!(board.instruction(2).contains("Card 2"));
    let stopped = board.wait_stopped();
    assert_eq!(stopped["stop"]["kind"], "nothing_left", "{stopped}");
    assert_eq!(board.runs_started(), 2);
    // The board moved each card to Doing when it launched its run.
    assert_eq!(lane_names(&board), ["doing", "doing"]);
}

fn lane_names(board: &Board) -> Vec<&'static str> {
    (0..board.cards.len())
        .map(|i| board.lane(i).as_str())
        .collect()
}

#[test]
fn a_failed_run_stops_the_series_and_pressing_again_continues_from_it() {
    let board = Board::start(&[&[0], &[1]], 2, None);
    board.touch("exit-1", "3");
    board.post("/start");
    let stopped = board.wait_stopped();
    assert_eq!(stopped["stop"]["kind"], "failed", "{stopped}");
    assert_eq!(stopped["stop"]["taskId"], board.cards[0]);
    assert!(
        stopped["stop"]["message"]
            .as_str()
            .unwrap()
            .contains("exit code 3")
    );
    assert_eq!(board.runs_started(), 1, "the second card did not start");

    // Pressing a second time continues from the card that failed: it runs again (and now
    // ends well), then the next card runs.
    board.post("/start");
    board.wait_for("both runs", |b| b.runs_started() == 3);
    board.wait_for("the instructions", |b| b.instruction(3).contains("Card"));
    assert!(board.instruction(2).contains("Card 1"));
    assert!(board.instruction(3).contains("Card 2"));
    assert_eq!(board.wait_stopped()["stop"]["kind"], "nothing_left");
}

#[test]
fn a_card_without_a_tool_stops_the_series_after_the_cards_before_it() {
    let board = Board::start(&[&[0], &[1]], 2, Some(1));
    board.post("/start");
    let stopped = board.wait_stopped();
    assert_eq!(stopped["stop"]["kind"], "no_tool", "{stopped}");
    assert_eq!(stopped["stop"]["taskId"], board.cards[1]);
    assert_eq!(board.runs_started(), 1);
}

#[test]
fn cards_of_one_wave_start_one_after_another_when_the_workspace_is_shared() {
    let board = Board::start(&[&[0, 1]], 2, None);
    board.touch("hold-1", "");
    board.post("/start");
    board.wait_for("the first run", |b| b.runs_started() == 1);
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(board.runs_started(), 1, "one workspace, one session");
    board.touch("release-1", "");
    board.wait_for("the second run", |b| b.runs_started() == 2);
    assert_eq!(board.wait_stopped()["stop"]["kind"], "nothing_left");
}

#[test]
fn pressing_start_twice_starts_nothing_twice() {
    let board = Board::start(&[&[0], &[1]], 2, None);
    board.touch("hold-1", "");
    board.post("/start");
    board.post("/start");
    board.post("/start");
    board.wait_for("the first run", |b| b.runs_started() == 1);
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(board.runs_started(), 1);
}

#[test]
fn stop_stops_the_running_card_and_the_whole_series() {
    let board = Board::start(&[&[0], &[1]], 2, None);
    board.touch("hold-1", "");
    board.post("/start");
    board.wait_for("the first run", |b| b.runs_started() == 1);
    // The agent reports the card running, as the session does.
    board
        .store
        .move_work_task_for_user(
            &board.project,
            board.cards[0],
            Column::Doing,
            remote_agent_project::domain::ChangeContext {
                actor: Actor::Human,
                reason: String::new(),
            },
            Utc::now(),
        )
        .unwrap();
    let after = board.post("/stop");
    assert_eq!(after["state"], "stopped");
    assert_eq!(after["stop"]["kind"], "person");
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(board.runs_started(), 1, "the second card never starts");
    assert_eq!(board.series()["state"], "stopped");
}

#[test]
fn a_restart_keeps_the_stop_and_never_starts_a_card_twice() {
    let mut board = Board::start(&[&[0], &[1]], 2, None);
    board.touch("exit-1", "3");
    board.post("/start");
    let before = board.wait_stopped();
    board.restart();
    let after = board.series();
    assert_eq!(after["state"], "stopped");
    assert_eq!(after["stop"], before["stop"]);
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(board.runs_started(), 1, "a restart starts nothing");

    // Continuing after the restart goes on from the failed card.
    board.post("/start");
    board.wait_for("the runs", |b| b.runs_started() == 3);
    assert_eq!(board.wait_stopped()["stop"]["kind"], "nothing_left");
}

#[test]
fn a_restart_of_a_running_series_does_not_start_its_card_again() {
    let mut board = Board::start(&[&[0], &[1]], 2, None);
    board.touch("hold-1", "");
    board.post("/start");
    board.wait_for("the first run", |b| b.runs_started() == 1);
    board.restart();
    std::thread::sleep(Duration::from_secs(5));
    assert_eq!(board.series()["state"], "running");
    assert!(
        board.runs_started() <= 2,
        "recovery may resume the run; the series starts nothing"
    );
    assert!(
        !board.instruction(2).contains("Card 2"),
        "the second card waits for the first"
    );
}
