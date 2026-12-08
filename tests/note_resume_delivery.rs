//! A note for a card that is not running resumes the card's saved provider session and hands
//! the note over (`way=resume`). The provider is a stand-in `claude` script on `PATH` that
//! records its arguments. Each test runs in its own process, so the `PATH` change is private.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use chrono::Utc;
use common::{Running, multipart};
use serde_json::Value;

/// The stand-in provider: it records its arguments as `args-<n>.txt`, prints the init event of
/// the session it was given (`--session-id`, or `--resume`), and the second start waits for `go`
/// before it ends its turn. Our own agent ends the session once the turn is over.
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
if [ "$n" = 2 ]; then
  i=0
  while [ ! -f "$OUT/go" ] && [ $i -lt 200 ]; do sleep 0.1; i=$((i+1)); done
fi
echo '{{"type":"result","subtype":"success","session_id":"'"$sid"'","result":"ok","permission_denials":[]}}'
cat > /dev/null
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
    server: Running,
    project: ProjectId,
    card: i64,
    store: FileStore,
}

impl Board {
    fn start(with_tool: bool) -> Board {
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let workspace = home.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        store
            .bind_folder(&project, &std::fs::canonicalize(&workspace).unwrap())
            .unwrap();
        let tool = with_tool.then_some("claude-code");
        let agent = store
            .register_agent(
                &project,
                "Coder",
                board_core::business::store::AgentRoles::NONE,
                tool,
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
        let server = Running::start(home.path());
        Board {
            home,
            out,
            server,
            project,
            card,
            store,
        }
    }

    fn url(&self, tail: &str) -> String {
        format!("/api/projects/{}/{tail}", self.project)
    }

    fn run_now(&self) -> u16 {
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
        let body = serde_json::from_str(&reply.body).unwrap_or(Value::Null);
        (reply.status, body)
    }

    fn run_state(&self) -> Value {
        let reply = self
            .server
            .get(&self.url(&format!("tasks/{}/run", self.card)));
        serde_json::from_str(&reply.body).unwrap()
    }

    fn notes(&self) -> Vec<Value> {
        let reply = self
            .server
            .get(&self.url(&format!("tasks/{}/notes", self.card)));
        let body: Value = serde_json::from_str(&reply.body).unwrap();
        body["notes"].as_array().unwrap().clone()
    }

    fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The first message the n-th start was given on its stdin.
    fn stdin(&self, n: u32) -> String {
        std::fs::read_to_string(self.out.join(format!("stdin-{n}.txt"))).unwrap_or_default()
    }

    fn args(&self, n: u32) -> String {
        std::fs::read_to_string(self.out.join(format!("args-{n}.txt"))).unwrap_or_default()
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = std::fs::write(self.out.join("go"), "");
        let _ = &self.home;
        let _ = &self.store;
    }
}

#[test]
fn a_note_for_a_stopped_card_resumes_its_saved_session_and_is_delivered_by_resume() {
    let board = Board::start(true);
    // A card in Doing that never ran has no session to resume: the note starts the card's agent
    // in a new session, with no question to the person, and the card's history says so.
    assert_eq!(board.run_state()["savedSession"], false);
    let (status, body) = board.send("Before any run.");
    assert_eq!(status, 201, "{body}");
    assert!(body.get("resumedWorkId").is_none(), "{body}");
    assert!(body["startedWorkId"].as_i64().is_some(), "{body}");
    assert!(body.get("deliveryRefused").is_none(), "{body}");
    let task = board.store.task(&board.project, board.card).unwrap();
    assert!(
        task.history
            .iter()
            .any(|h| h.reason.contains("the board started its agent")),
        "{:?}",
        task.history
    );
    board.wait_for("the first run to end", |b| {
        b.run_state()["state"] == "ended"
    });
    // The run's first instruction carried the earlier note.
    assert!(
        board.stdin(1).contains("Before any run."),
        "{}",
        board.stdin(1)
    );
    assert_eq!(board.notes()[0]["delivery"]["way"], "brief");

    // The ended run left a session a note can resume, and the run state says so.
    assert_eq!(board.run_state()["savedSession"], true);

    let (status, body) = board.send("Use the new API.");
    assert_eq!(status, 201, "{body}");
    assert!(body["resumedWorkId"].as_i64().is_some(), "{body}");
    assert_eq!(body["request"]["delivery"]["state"], "delivered");
    assert_eq!(body["request"]["delivery"]["way"], "resume");

    board.wait_for("the resumed run to start", |b| {
        !b.args(2).is_empty() && b.run_state()["state"] == "running"
    });
    let args = board.args(2);
    let lines: Vec<&str> = args.lines().collect();
    let at = lines
        .iter()
        .position(|l| *l == "--resume")
        .expect("--resume");
    // The session the first run opened, which our own agent chose with `--session-id`.
    let first_args = board.args(1);
    let first_lines: Vec<&str> = first_args.lines().collect();
    let opened = first_lines
        .iter()
        .position(|l| *l == "--session-id")
        .expect("--session-id");
    assert_eq!(lines[at + 1], first_lines[opened + 1]);
    // The resumed session is asked to continue, with the card as it is now and the note.
    let first = board.stdin(2);
    assert!(first.contains("Continue the work of board task"), "{first}");
    assert!(first.contains("do it"), "{first}");
    assert!(first.contains("Use the new API."), "{first}");

    // The resumed run is live: a note sent now is typed into it, not started as a second run.
    let (status, body) = board.send("While you work.");
    assert_eq!(status, 201, "{body}");
    assert!(body["liveWorkId"].as_i64().is_some(), "{body}");
    assert_eq!(body["request"]["delivery"]["way"], "live");
    std::fs::write(board.out.join("go"), "").unwrap();
    board.wait_for("the resumed run to end", |b| {
        b.run_state()["state"] == "ended"
    });
}

#[test]
fn a_note_is_refused_without_a_tool_and_starts_a_new_session_for_another_tool() {
    let board = Board::start(true);
    assert_eq!(board.run_now(), 202);
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    let reassign = |name: &str, tool: Option<&str>| {
        let agent = board
            .store
            .register_agent(
                &board.project,
                name,
                board_core::business::store::AgentRoles::NONE,
                tool,
                Utc::now(),
            )
            .unwrap();
        board
            .store
            .assign_task_agent(
                &board.project,
                board.card,
                Some(&agent.id),
                &board_core::system::runs::state::overlay_tasks,
                Utc::now(),
            )
            .unwrap();
    };
    reassign("Plain", None);
    let (status, body) = board.send("Anyone there?");
    assert_eq!(status, 409, "{body}");
    assert!(
        body["error"]["reason"]
            .as_str()
            .unwrap()
            .contains("no agent with a tool")
    );
    assert!(board.notes().is_empty(), "a refused note is not stored");
    // The saved session belongs to Claude Code, so a Codex run starts a new session, and the
    // card's history says why.
    reassign("Other tool", Some("codex"));
    let (status, body) = board.send("Anyone there?");
    assert_eq!(status, 201, "{body}");
    assert!(body["startedWorkId"].as_i64().is_some(), "{body}");
    let task = board.store.task(&board.project, board.card).unwrap();
    assert!(
        task.history
            .iter()
            .any(|h| h.reason.contains("belongs to claude_code")
                && h.reason.contains("starts a new session")),
        "{:?}",
        task.history
    );
    assert!(
        board.args(2).is_empty(),
        "the stand-in Claude Code did not start"
    );
}

#[test]
fn a_note_resume_refuses_missing_execution_role_and_deleted_agent_with_clear_reasons() {
    let board = Board::start(true);
    let project = &board.project;
    let store = &board.store;
    // Run the card once so it has a saved session, then move it to Todo so its agent can be
    // archived while the saved session remains.
    assert_eq!(board.run_now(), 202);
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    let agent_id = store.task(project, board.card).unwrap().agent_id.unwrap();
    store
        .move_work_task_for_user(
            project,
            board.card,
            Column::Todo,
            ChangeContext {
                actor: Actor::Human,
                reason: String::new(),
            },
            Utc::now(),
        )
        .unwrap();
    store
        .archive_agent(
            project,
            &agent_id,
            &board_core::system::runs::state::overlay_tasks,
            Utc::now(),
        )
        .unwrap();

    // Note resume when the assigned agent was deleted (archived).
    let (status, body) = board.send("Please follow up.");
    assert_eq!(status, 409, "{body}");
    let reason = body["error"]["reason"].as_str().unwrap();
    assert!(
        reason.contains("deleted") && reason.contains("choose another agent"),
        "{body}"
    );
    assert!(!reason.contains("tool"), "{body}");
    assert!(board.notes().is_empty(), "a refused note is not stored");

    // Note resume for a card without a stored agentId when no live agent has the execution role.
    // Create an unassigned card while only a planning agent exists, run it once after temporarily
    // enabling the execution role, then remove the execution role again.
    let planner = store
        .register_agent(
            project,
            "Planner",
            board_core::business::store::AgentRoles {
                planning: true,
                execution: false,
            },
            Some("claude-code"),
            Utc::now(),
        )
        .unwrap();
    let unassigned = store
        .create_task(
            project,
            NewTask {
                title: "Unassigned".into(),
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
        .update_agent(
            project,
            &planner.id,
            None,
            Some(board_core::business::store::AgentRoles::BOTH),
            None,
            None,
        )
        .unwrap();
    std::fs::write(board.out.join("go"), "").unwrap();
    let started = board.server.write(
        "POST",
        &board.url(&format!("tasks/{unassigned}/run")),
        Some("{}"),
    );
    assert_eq!(started.status, 202, "{}", started.body);
    board.wait_for("the unassigned card run to end", |b| {
        let reply = b.server.get(&b.url(&format!("tasks/{unassigned}/run")));
        let json: Value = serde_json::from_str(&reply.body).unwrap();
        json["state"] == "ended"
    });
    // Drop the execution role again so the card with no stored agentId can no longer resolve one.
    store
        .update_agent(
            project,
            &planner.id,
            None,
            Some(board_core::business::store::AgentRoles {
                planning: true,
                execution: false,
            }),
            None,
            None,
        )
        .unwrap();
    let reply = board.server.write_multipart(
        "POST",
        &board.url("messages/requests"),
        multipart(
            "b0und",
            &[
                ("text", "Resume without execution role"),
                ("targetTaskId", &unassigned.to_string()),
            ],
            &[],
        ),
        "b0und",
    );
    let body: Value = serde_json::from_str(&reply.body).unwrap_or(Value::Null);
    assert_eq!(reply.status, 409, "{body}");
    assert_eq!(body["error"]["code"], "no_agent_for_role", "{body}");
    let reason = body["error"]["reason"].as_str().unwrap();
    assert!(
        reason.contains("execution role") && reason.contains("settings"),
        "{body}"
    );
    assert!(!reason.contains("tool"), "{body}");
}

/// A 1x1 PNG.
const PNG: [u8; 70] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x64, 0x60, 0xf8, 0x5f,
    0x0f, 0x00, 0x02, 0x87, 0x01, 0x80, 0xeb, 0x47, 0xba, 0x92, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

#[test]
fn the_notes_of_a_card_name_their_images_and_the_message_route_serves_them() {
    let board = Board::start(true);
    let reply = board.server.write_multipart(
        "POST",
        &board.url("messages/requests"),
        multipart(
            "b0und",
            &[
                ("text", "See the shot."),
                ("targetTaskId", &board.card.to_string()),
            ],
            &[("images", "shot.png", &PNG)],
        ),
        "b0und",
    );
    assert_eq!(reply.status, 201, "{}", reply.body);
    board.send("No picture here.");
    let notes = board.notes();
    assert_eq!(notes[0]["images"], serde_json::json!(["shot.png"]));
    assert_eq!(notes[1]["images"], serde_json::json!([]));
    let id = notes[0]["id"].as_str().unwrap();
    let image = board
        .server
        .get(&board.url(&format!("messages/{id}/attachments/shot.png")));
    assert_eq!(image.status, 200);
}

impl Board {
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

    fn run_with(&self, body: &str) -> (u16, Value) {
        let reply = self.server.write(
            "POST",
            &self.url(&format!("tasks/{}/run", self.card)),
            Some(body),
        );
        (
            reply.status,
            serde_json::from_str(&reply.body).unwrap_or(Value::Null),
        )
    }
}

#[test]
fn a_note_starts_no_run_of_a_planned_epics_card_alone_and_waits() {
    let board = Board::start(true);
    assert_eq!(board.run_now(), 202);
    board.wait_for("the first run to end", |b| {
        b.run_state()["state"] == "ended"
    });
    // The card joins a planned epic: its saved session is not resumed by a note any more.
    board.join_planned_epic();
    assert_eq!(board.run_state()["forced"], false);
    let (status, body) = board.send("Use the new API.");
    assert_eq!(status, 201, "{body}");
    assert!(body.get("resumedWorkId").is_none(), "{body}");
    assert_eq!(body["request"]["delivery"]["state"], "pending");
    // The person and the card's history are told why the board started nothing.
    let reason = body["deliveryRefused"].as_str().unwrap_or_default();
    assert!(reason.contains("epic PLAN"), "{body}");
    let task = board.store.task(&board.project, board.card).unwrap();
    assert!(
        task.history
            .iter()
            .any(|h| h.reason.contains("run of its epic PLAN")),
        "{:?}",
        task.history
    );
    std::thread::sleep(Duration::from_secs(1));
    assert!(board.args(2).is_empty(), "no second run starts");
    // Nor does the board page's start.
    let (status, body) = board.run_with("{}");
    assert_eq!(status, 409, "{body}");
    assert_eq!(body["error"]["code"], "epic_run_required", "{body}");
}

#[test]
fn a_note_continues_a_run_a_person_had_started_alone_with_force() {
    let board = Board::start(true);
    board.join_planned_epic();
    let (status, body) = board.run_with(r#"{"force":true}"#);
    assert_eq!(status, 202, "{body}");
    board.wait_for("the forced run to end", |b| {
        b.run_state()["state"] == "ended"
    });
    assert_eq!(board.run_state()["forced"], true);
    let (status, body) = board.send("Use the new API.");
    assert_eq!(status, 201, "{body}");
    assert!(body["resumedWorkId"].as_i64().is_some(), "{body}");
    assert_eq!(body["request"]["delivery"]["way"], "resume");
    std::fs::write(board.out.join("go"), "").unwrap();
    board.wait_for("the resumed run to end", |b| {
        b.run_state()["state"] == "ended"
    });
    // The continued run keeps the exception.
    assert_eq!(board.run_state()["forced"], true);
}

impl Board {
    fn to_lane(&self, lane: Column) {
        self.store
            .move_work_task_for_user(
                &self.project,
                self.card,
                lane,
                ChangeContext {
                    actor: Actor::Human,
                    reason: String::new(),
                },
                Utc::now(),
            )
            .unwrap();
    }

    fn add_planner(&self) {
        self.store
            .register_agent(
                &self.project,
                "Planner",
                board_core::business::store::AgentRoles {
                    planning: true,
                    execution: false,
                },
                Some("claude-code"),
                Utc::now(),
            )
            .unwrap();
    }

    fn request_run_state(&self, id: &str) -> Value {
        let reply = self.server.get(&self.url(&format!("messages/{id}/run")));
        serde_json::from_str(&reply.body).unwrap_or(Value::Null)
    }

    fn card_log(&self) -> String {
        let reply = self
            .server
            .get(&self.url(&format!("tasks/{}/run/log", self.card)));
        reply.body
    }
}

#[test]
fn a_note_to_a_todo_card_that_never_ran_starts_the_planning_agent_not_the_cards_own() {
    let board = Board::start(true);
    board.to_lane(Column::Todo);
    board.add_planner();
    let (status, body) = board.send("Also cover the phone layout.");
    assert_eq!(status, 201, "{body}");
    let planned = body["plannedWorkId"].as_i64().expect("a planning run");
    assert!(body.get("startedWorkId").is_none(), "{body}");
    assert_eq!(body["request"]["delivery"]["way"], "plan", "{body}");
    let note = body["request"]["id"].as_str().unwrap().to_owned();
    board.wait_for("the planning run to end", |b| {
        b.request_run_state(&note)["state"] == "ended"
    });
    // The planning session got the card and the note, in plan mode.
    let first = board.stdin(1);
    assert!(first.contains("Revise board task"), "{first}");
    assert!(first.contains("Also cover the phone layout."), "{first}");
    assert!(board.args(1).contains("plan"), "{}", board.args(1));
    // The card did not run, stays in Todo, and its history says what the board did.
    assert_eq!(board.run_state()["savedSession"], false);
    let task = board.store.task(&board.project, board.card).unwrap();
    assert_eq!(task.task_status, Column::Todo);
    assert!(
        task.history
            .iter()
            .any(|h| h.reason.contains("started the planning agent")),
        "{:?}",
        task.history
    );
    // The card's run log shows the planning run among its runs.
    let log = board.card_log();
    assert!(log.contains(&format!("\"workId\":{planned}")), "{log}");
}

#[test]
fn a_note_to_a_card_that_cannot_start_is_kept_and_says_why() {
    let board = Board::start(true);
    board.to_lane(Column::Todo);
    // No agent has the planning role: the note is kept, and the person and the history are told.
    let (status, body) = board.send("Revise it.");
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["request"]["delivery"]["state"], "pending");
    let reason = body["deliveryRefused"].as_str().unwrap_or_default();
    assert!(reason.contains("planning role"), "{body}");
    let task = board.store.task(&board.project, board.card).unwrap();
    assert!(
        task.history
            .iter()
            .any(|h| h.reason.contains("planning role")),
        "{:?}",
        task.history
    );
    assert!(board.args(1).is_empty(), "nothing started");

    // A card that ran and was moved back to Todo resumes its own agent instead.
    board.to_lane(Column::Doing);
    assert_eq!(board.run_now(), 202);
    board.wait_for("the run to end", |b| b.run_state()["state"] == "ended");
    board.to_lane(Column::Todo);
    board.add_planner();
    let (status, body) = board.send("Later.");
    assert_eq!(status, 201, "{body}");
    assert!(body["resumedWorkId"].as_i64().is_some(), "{body}");
    std::fs::write(board.out.join("go"), "").unwrap();
    board.wait_for("the resumed run to end", |b| {
        b.run_state()["state"] == "ended"
    });

    // A card that is done takes no note at all.
    board.to_lane(Column::Done);
    let (status, body) = board.send("One more thing.");
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["error"]["code"], "note_target_closed", "{body}");
}
