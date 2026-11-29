//! Handing a card to another agent (AC-1 to AC-4 of the hand-off): the lane stays and one history
//! entry says who changed to whom; the new agent receives the answers the old one left open;
//! `nextTasks`, `wait`, and the hook never hand work to a different agent; and sessions of
//! different tasks waiting at once each receive only their own questions and answers.

use agent_project::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState};
use agent_project::error::AgpjError;
use agent_project::file_store::{ConnectionOrigin, FileStore, enter_session_writes};
use chrono::{DateTime, TimeZone, Utc};
use serde_json::Value;
use std::sync::Mutex;

#[path = "support/qa.rs"]
mod qa;

static SESSION_ENV_LOCK: Mutex<()> = Mutex::new(());

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 24, 9, 0, 0).unwrap()
}

fn ctx(actor: Actor) -> ChangeContext {
    ChangeContext {
        actor,
        reason: String::new(),
    }
}

struct Fx {
    root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
    /// The default agent, then a second one named "Other".
    a: String,
    b: String,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Alpha", t0()).unwrap().id;
    let mut fx = Fx {
        root,
        store,
        project,
        a: String::new(),
        b: String::new(),
    };
    // The first AI task creates the default agent.
    fx.task(Column::Todo);
    fx.a = fx.store.list_agents(&fx.project).unwrap()[0].id.clone();
    fx.b = fx
        .store
        .register_agent(&fx.project, "Other", "", None, t0())
        .unwrap()
        .id;
    fx
}

impl Fx {
    fn task(&self, lane: Column) -> i64 {
        let id = self
            .store
            .create_task(
                &self.project,
                NewTask {
                    title: "work".into(),
                    description: String::new(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                t0(),
            )
            .unwrap()
            .id;
        if lane != Column::Todo {
            self.store
                .move_work_task_for_user(&self.project, id, lane, ctx(Actor::Human), t0())
                .unwrap();
        }
        id
    }

    fn connect(&self, agent: &str, session: &str) -> String {
        let code = self
            .store
            .issue_connect_code(&self.project, agent, false, t0())
            .unwrap();
        self.store
            .exchange_connect_code(
                &self.project,
                &code.code,
                ConnectionOrigin::External,
                "claude-code",
                session,
                t0(),
            )
            .unwrap()
            .secret
    }

    fn give(&self, id: i64, agent: &str) {
        self.store
            .assign_task_agent(&self.project, id, Some(agent), Utc::now())
            .unwrap();
    }

    fn view(&self, id: i64) -> agent_project::file_store::model::TaskView {
        self.store.task(&self.project, id).unwrap()
    }

    /// A real `agpj` process as one session.
    fn cli(&self, session: &str, secret: &str, args: &[&str]) -> (i32, String, String) {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_agpj"))
            .env("AGPJ_AUTOSTART", "0")
            .env("AGPJ_HOME", self.root.path())
            .env("CLAUDE_CODE_SESSION_ID", session)
            .env("AGPJ_CONNECTION_SECRET", secret)
            .current_dir(self.root.path())
            .args(["--project", "Alpha", "--json"])
            .args(args)
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    fn cli_json(&self, session: &str, secret: &str, args: &[&str]) -> Value {
        let (code, out, err) = self.cli(session, secret, args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        serde_json::from_str(out.lines().last().unwrap()).unwrap()
    }

    fn wait_task(&self, session: &str, secret: &str) -> Value {
        self.cli_json(
            session,
            secret,
            &["wait", "--until", "task", "--idle-timeout", "30"],
        )
    }

    fn progress(&self, session: &str, secret: &str) -> Value {
        self.cli_json(session, secret, &["progress"])
    }
}

fn next_ids(table: &Value) -> Vec<i64> {
    table["nextTasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_i64().unwrap())
        .collect()
}

fn answer_ids(table: &Value) -> Vec<String> {
    table["answers"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| x["id"].as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}

// AC-1

#[test]
fn a_reassignment_keeps_the_lane_and_writes_one_entry_naming_both_agents() {
    let fx = fx();
    for lane in [Column::Todo, Column::Doing] {
        let id = fx.task(lane);
        let before = fx.view(id);
        fx.give(id, &fx.b);
        let after = fx.view(id);
        assert_eq!(after.task_status, lane, "the lane stays");
        assert_eq!(after.agent_id.as_deref(), Some(fx.b.as_str()));
        assert_eq!(after.history.len(), before.history.len() + 1, "one entry");
        let reason = &after.history.last().unwrap().reason;
        assert!(
            reason.contains("Other")
                && reason.contains(&fx.store.list_agents(&fx.project).unwrap()[0].name),
            "{reason}"
        );
        assert_eq!(
            after.assignment_generation,
            before.assignment_generation + 1
        );
        // The same agent again changes nothing and writes nothing.
        fx.give(id, &fx.b);
        assert_eq!(fx.view(id).history.len(), after.history.len());
    }
}

#[test]
fn a_running_card_handed_over_waits_in_the_same_single_entry() {
    let _env = SESSION_ENV_LOCK.lock().unwrap();
    let fx = fx();
    let id = fx.task(Column::Doing);
    let secret_a = fx.connect(&fx.a, "claude:a");
    fx.cli_json(
        "a",
        &secret_a,
        &["state", &id.to_string(), "running", "--actor", "ai"],
    );
    assert_eq!(fx.view(id).agent_status, RunState::Running);
    let before = fx.view(id).history.len();
    fx.give(id, &fx.b);
    let after = fx.view(id);
    assert_eq!(after.task_status, Column::Doing);
    assert_eq!(after.agent_status, RunState::Paused);
    assert_eq!(after.run_connection_id, None);
    assert_eq!(after.history.len(), before + 1);
}

#[test]
fn after_a_b_a_the_first_runs_connection_no_longer_holds_the_run() {
    let _env = SESSION_ENV_LOCK.lock().unwrap();
    let fx = fx();
    let id = fx.task(Column::Doing);
    let secret_a = fx.connect(&fx.a, "claude:a");
    fx.cli_json(
        "a",
        &secret_a,
        &["state", &id.to_string(), "running", "--actor", "ai"],
    );
    let first = fx.view(id);
    let history = first.history.len();

    fx.give(id, &fx.b);
    // While B holds the card, the first A's writes are refused.
    {
        // SAFETY: serialized by SESSION_ENV_LOCK; restored below.
        unsafe { std::env::set_var("AGPJ_CONNECTION_SECRET", &secret_a) };
        let _session = enter_session_writes(fx.root.path().to_path_buf());
        let err = fx
            .store
            .add_result(&fx.project, id, result_input(), t0())
            .unwrap_err();
        assert!(matches!(err, AgpjError::NotAssignee { .. }), "{err:?}");
        unsafe { std::env::remove_var("AGPJ_CONNECTION_SECRET") };
    }
    fx.give(id, &fx.a);
    let back = fx.view(id);
    assert_eq!(back.assignment_generation, first.assignment_generation + 2);
    assert_eq!(back.history.len(), history + 2, "one entry per hand-over");
    assert_eq!(back.task_status, Column::Doing);
    // The run the first A held is gone: the card waits, owned by no connection.
    assert_eq!(back.agent_status, RunState::Paused);
    assert_eq!(back.run_connection_id, None);
    // A takes the card up again only by starting a new run.
    fx.cli_json(
        "a",
        &secret_a,
        &["state", &id.to_string(), "running", "--actor", "ai"],
    );
    assert_eq!(fx.view(id).agent_status, RunState::Running);
}

fn result_input() -> agent_project::file_store::ResultInput {
    agent_project::file_store::ResultInput {
        kind: agent_project::domain::ResultKind::Progress,
        title: Some("part".into()),
        summary: "A part is done.".into(),
        link: None,
        images: Vec::new(),
        key: None,
        published: None,
        plan: None,
    }
}

// AC-2

#[test]
fn the_new_agent_receives_the_answer_and_resumes_without_the_person_repeating_it() {
    let _env = SESSION_ENV_LOCK.lock().unwrap();
    let fx = fx();
    let id = fx.task(Column::Doing);
    let secret_a = fx.connect(&fx.a, "claude:a");
    let secret_b = fx.connect(&fx.b, "claude:b");
    fx.cli_json(
        "a",
        &secret_a,
        &["state", &id.to_string(), "running", "--actor", "ai"],
    );
    let question = qa::ask(
        &fx.store,
        &fx.project,
        &[id],
        "Which way?",
        &[("a", "A"), ("b", "B")],
    );
    assert_eq!(fx.view(id).agent_status, RunState::Paused);

    // The person hands the card over while the question is open, then answers it.
    fx.give(id, &fx.b);
    qa::answer(&fx.store, &fx.project, &question.id, Some("a"), None);

    // The old assignee is not handed the answer; the new one is, in the table and in `wait`.
    assert!(answer_ids(&fx.progress("a", &secret_a)).is_empty());
    assert_eq!(
        answer_ids(&fx.progress("b", &secret_b)),
        vec![question.id.clone()]
    );
    let waited = fx.wait_task("b", &secret_b);
    assert_eq!(waited["kind"], "answers");
    assert_eq!(waited["answers"][0]["id"], question.id.as_str());
    assert_eq!(waited["answers"][0]["choiceId"], "a");

    // The old assignee cannot take the answer in; the new one can, and the card resumes on B.
    let (code, _, err) = fx.cli(
        "a",
        &secret_a,
        &["message", "accept", &question.id, "--actor", "ai"],
    );
    assert_ne!(code, 0, "{err}");
    fx.cli_json(
        "b",
        &secret_b,
        &["message", "accept", &question.id, "--actor", "ai"],
    );
    let resumed = fx.view(id);
    assert_eq!(resumed.agent_status, RunState::Running);
    assert_eq!(resumed.agent_id.as_deref(), Some(fx.b.as_str()));
}

// AC-3 and AC-4

#[test]
fn next_tasks_wait_and_the_hook_hand_each_session_only_its_own_agents_work() {
    let _env = SESSION_ENV_LOCK.lock().unwrap();
    let fx = fx();
    let one = fx.task(Column::Doing);
    let two = fx.task(Column::Doing);
    fx.give(two, &fx.b);
    let secret_a = fx.connect(&fx.a, "claude:a");
    let secret_b = fx.connect(&fx.b, "claude:b");

    let table_a = fx.progress("a", &secret_a);
    let table_b = fx.progress("b", &secret_b);
    assert!(next_ids(&table_a).contains(&one) && !next_ids(&table_a).contains(&two));
    assert_eq!(next_ids(&table_b), vec![two]);

    // Both sessions wait at the same moment; each is handed its own card, never the other's.
    let (ra, rb) = std::thread::scope(|scope| {
        let a = scope.spawn(|| fx.wait_task("a", &secret_a));
        let b = scope.spawn(|| fx.wait_task("b", &secret_b));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_eq!(ra["kind"], "task");
    assert_ne!(ra["task"]["id"], two, "never the other agent's card");
    assert!(ra["task"]["id"] == 1 || ra["task"]["id"] == one);
    assert_eq!(rb["kind"], "task");
    assert_eq!(rb["task"]["id"], two);

    // The hook shows the session's own next tasks.
    // SAFETY: serialized by SESSION_ENV_LOCK; restored below.
    unsafe { std::env::set_var("AGPJ_CONNECTION_SECRET", &secret_b) };
    let out = agent_project::agent::hook::run(
        "claude",
        &mut std::io::Cursor::new(r#"{"hook_event_name":"SessionStart"}"#),
        &fx.root.path().join("shared"),
        Some("Alpha"),
    )
    .unwrap();
    unsafe { std::env::remove_var("AGPJ_CONNECTION_SECRET") };
    let parsed: Value = serde_json::from_str(&out).unwrap();
    let context = parsed["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    let table: Value =
        serde_json::from_str(context.strip_prefix("AGPJ_PROGRESS\n").unwrap()).unwrap();
    assert_eq!(next_ids(&table), vec![two]);
}

#[test]
fn answers_of_different_tasks_reach_their_own_assignee_and_no_fetch_takes_anothers() {
    let _env = SESSION_ENV_LOCK.lock().unwrap();
    let fx = fx();
    let one = fx.task(Column::Doing);
    let two = fx.task(Column::Doing);
    fx.give(two, &fx.b);
    let secret_a = fx.connect(&fx.a, "claude:a");
    let secret_b = fx.connect(&fx.b, "claude:b");
    let q1 = qa::ask(
        &fx.store,
        &fx.project,
        &[one],
        "First?",
        &[("x", "X"), ("z", "Z")],
    );
    let q2 = qa::ask(
        &fx.store,
        &fx.project,
        &[two],
        "Second?",
        &[("y", "Y"), ("w", "W")],
    );
    qa::answer(&fx.store, &fx.project, &q1.id, Some("x"), None);
    qa::answer(&fx.store, &fx.project, &q2.id, Some("y"), None);

    // Each session's table and `wait` carry only its own answer.
    assert_eq!(
        answer_ids(&fx.progress("a", &secret_a)),
        vec![q1.id.clone()]
    );
    assert_eq!(
        answer_ids(&fx.progress("b", &secret_b)),
        vec![q2.id.clone()]
    );
    let (wa, wb) = std::thread::scope(|scope| {
        let a = scope.spawn(|| fx.wait_task("a", &secret_a));
        let b = scope.spawn(|| fx.wait_task("b", &secret_b));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_eq!(wa["answers"].as_array().unwrap().len(), 1);
    assert_eq!(wa["answers"][0]["id"], q1.id.as_str());
    assert_eq!(wb["answers"].as_array().unwrap().len(), 1);
    assert_eq!(wb["answers"][0]["id"], q2.id.as_str());

    // A fetch of the other task's question hands over nothing and accepts nothing.
    let (_, _, _) = fx.cli("a", &secret_a, &["message", "wait", &q2.id]);
    let still = fx.cli_json("b", &secret_b, &["progress"]);
    assert_eq!(
        answer_ids(&still),
        vec![q2.id.clone()],
        "not marked as received"
    );
    let (code, _, _) = fx.cli(
        "a",
        &secret_a,
        &["message", "accept", &q2.id, "--actor", "ai"],
    );
    assert_ne!(code, 0);

    // The right assignee still takes it in and resumes.
    fx.cli_json(
        "b",
        &secret_b,
        &["message", "accept", &q2.id, "--actor", "ai"],
    );
    assert!(answer_ids(&fx.progress("b", &secret_b)).is_empty());
    assert_eq!(
        answer_ids(&fx.progress("a", &secret_a)),
        vec![q1.id.clone()]
    );
}
