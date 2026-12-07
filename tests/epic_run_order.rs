//! A card of an epic runs only after the cards of the waves before its own are done, also when a
//! person explicitly runs it alone (`force`) outside the epic's run. The provider
//! is a stand-in `claude` script on `PATH`. Each test runs in its own process, so the `PATH`
//! change is private.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::business::store::model::NewEpic;
use board_core::business::store::validate::EpicId;
use board_core::domain::{Actor, Assignee, Column, NewTask, ProjectId};
use chrono::Utc;
use common::Running;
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
    _home: tempfile::TempDir,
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
        Board::start_in("SER", waves, card_count, no_tool)
    }

    /// [`Board::start`] with the cards in the epic `epic_id`, made unless the project has it.
    fn start_in(
        epic_id: &str,
        waves: &[&[usize]],
        card_count: usize,
        no_tool: Option<usize>,
    ) -> Board {
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let workspace = home.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        store
            .bind_folder(&project, &std::fs::canonicalize(&workspace).unwrap())
            .unwrap();
        let coder = store
            .register_agent(
                &project,
                "Coder",
                board_core::business::store::AgentRoles::NONE,
                Some("claude-code"),
                Utc::now(),
            )
            .unwrap();
        let toolless = store
            .register_agent(
                &project,
                "Toolless",
                board_core::business::store::AgentRoles::NONE,
                None,
                Utc::now(),
            )
            .unwrap();
        let epic = EpicId::normalize(epic_id).unwrap();
        let made = store.create_epic(
            &project,
            NewEpic {
                id: epic_id.into(),
                name: "Series".into(),
                color: None,
                draft: None,
                document: None,
            },
            Utc::now(),
        );
        // A new project has the BUG epic already.
        if epic_id != "BUG" {
            made.unwrap();
        }
        let mut cards = Vec::new();
        for index in 0..card_count {
            let id = store
                .create_task(
                    &project,
                    NewTask {
                        title: format!("Card {}", index + 1),
                        description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\ndo it".into(),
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
                .assign_task_agent(
                    &project,
                    id,
                    Some(&agent.id),
                    &board_core::system::runs::state::overlay_tasks,
                    Utc::now(),
                )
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
        // Our own agent is the board's binary started again.
        unsafe { std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard")) };
        let server = Some(Running::start(home.path()));
        Board {
            _home: home,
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

    fn runs_started(&self) -> usize {
        std::fs::read_dir(&self.out)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("args-"))
            .count()
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        for n in 1..10 {
            let _ = std::fs::write(self.out.join(format!("release-{n}")), "");
        }
    }
}

impl Board {
    fn run(&self, card: usize, body: &str) -> common::Reply {
        let path = format!(
            "/api/projects/{}/tasks/{}/run",
            self.project, self.cards[card]
        );
        self.server().write("POST", &path, Some(body))
    }

    fn run_state(&self, card: usize) -> Value {
        let path = format!(
            "/api/projects/{}/tasks/{}/run",
            self.project, self.cards[card]
        );
        serde_json::from_str(&self.server().get(&path).body).unwrap()
    }

    /// The `run` event of the card's Detail: what its run button shows with the preview.
    fn detail_run(&self, card: usize) -> Value {
        let path = format!(
            "/api/projects/{}/tasks/{}/detail?sections=document",
            self.project, self.cards[card]
        );
        self.server()
            .get(&path)
            .body
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|event| event["type"] == "run")
            .expect("a run event")
    }

    fn wait_for_runs(&self, count: usize) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while self.runs_started() < count {
            assert!(Instant::now() < deadline, "the run never started");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

#[test]
fn a_card_behind_an_unfinished_card_is_refused_with_the_reason() {
    let board = Board::start(&[&[0], &[1]], 2, None);
    let reply = board.run(1, r#"{"force": true}"#);
    assert_eq!(reply.status, 409, "{}", reply.body);
    let body: Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(body["error"]["code"], "blocked_by_order");
    assert_eq!(body["blockedBy"], board.cards[0]);
    assert_eq!(board.runs_started(), 0);
    assert_eq!(board.run_state(1)["orderBlockedBy"], board.cards[0]);
    assert!(board.run_state(0)["orderBlockedBy"].is_null());
}

#[test]
fn a_card_runs_once_the_cards_before_it_are_done() {
    let board = Board::start(&[&[0], &[1]], 2, None);
    board
        .store
        .move_work_task_for_user(
            &board.project,
            board.cards[0],
            Column::Done,
            board_core::domain::ChangeContext {
                actor: Actor::Human,
                reason: String::new(),
            },
            Utc::now(),
        )
        .unwrap();
    assert!(board.run_state(1)["orderBlockedBy"].is_null());
    let reply = board.run(1, r#"{"force": true}"#);
    assert_eq!(reply.status, 202, "{}", reply.body);
    board.wait_for_runs(1);
}

#[test]
fn the_detail_gives_the_run_button_what_its_routes_give() {
    let board = Board::start(&[&[0], &[1]], 2, None);
    for card in 0..2 {
        let event = board.detail_run(card);
        assert_eq!(event["run"], board.run_state(card));
        let epic_path = format!("/api/projects/{}/epics/SER/run", board.project);
        let epic: Value = serde_json::from_str(&board.server().get(&epic_path).body).unwrap();
        assert_eq!(event["epicRun"], epic);
    }
    assert_eq!(board.detail_run(1)["run"]["orderBlockedBy"], board.cards[0]);
    assert!(board.detail_run(0)["run"]["orderBlockedBy"].is_null());
    assert!(board.detail_run(1)["run"]["agentId"].is_string());

    // The Detail follows a change of the files once the server has read them again.
    board
        .store
        .move_work_task_for_user(
            &board.project,
            board.cards[0],
            Column::Done,
            board_core::domain::ChangeContext {
                actor: Actor::Human,
                reason: String::new(),
            },
            Utc::now(),
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !board.detail_run(1)["run"]["orderBlockedBy"].is_null() {
        assert!(Instant::now() < deadline, "the Detail kept the old order");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn a_card_with_no_epic_runs_as_before() {
    let board = Board::start(&[&[0]], 2, None);
    // The second card is in the epic but in no wave: it follows the first card.
    assert_eq!(board.run(1, "{}").status, 409);
    let alone = board
        .store
        .create_task(
            &board.project,
            NewTask {
                title: "Alone".into(),
                description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\ndo it".into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            Utc::now(),
        )
        .unwrap()
        .id;
    let agent = board
        .store
        .task(&board.project, board.cards[0])
        .unwrap()
        .agent_id;
    board
        .store
        .assign_task_agent(
            &board.project,
            alone,
            agent.as_deref(),
            &board_core::system::runs::state::overlay_tasks,
            Utc::now(),
        )
        .unwrap();
    let path = format!("/api/projects/{}/tasks/{alone}/run", board.project);
    let reply = board.server().write("POST", &path, Some("{}"));
    assert_eq!(reply.status, 202, "{}", reply.body);
}

#[test]
fn running_out_of_order_on_purpose_starts_the_card_and_is_recorded() {
    let board = Board::start(&[&[0], &[1]], 2, None);
    let reply = board.run(1, r#"{"ignoreOrder": true, "force": true}"#);
    assert_eq!(reply.status, 202, "{}", reply.body);
    board.wait_for_runs(1);
    let card = board.store.task(&board.project, board.cards[1]).unwrap();
    assert!(
        card.history
            .iter()
            .any(|entry| entry.reason.contains("out of the order")),
        "{:?}",
        card.history
    );
}

#[test]
fn a_card_of_an_open_ended_epic_runs_on_its_own_whatever_the_order() {
    let board = Board::start_in("BUG", &[&[0], &[1]], 2, None);
    // The run is accepted without `ignoreOrder`: the epic's order does not refuse it.
    assert!(board.run_state(1)["orderBlockedBy"].is_null());
    let reply = board.run(1, "{}");
    assert_eq!(reply.status, 202, "{}", reply.body);
}
