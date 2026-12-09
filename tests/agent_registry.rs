//! Agents, connections, and the run state tied to a connection (AC-1 to AC-4 of the agent
//! registry): names and roles keep the ID, a code gives one connection, a second parent never
//! takes an agent over, and a running task returns to waiting when its connection ends or goes
//! quiet.

use board_core::business::store::{
    AgentRoles, ConnectionRole, FileStore, NewOrchestrator, STALE_RUN_SECONDS,
};
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState};
use board_core::error::CliError;
use board_core::foundation::database::documents;
use chrono::{DateTime, Duration, TimeZone, Utc};

#[path = "support/qa.rs"]
mod qa;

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
    _root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
}

/// The id of the connection shown with agent A-1, if it has one.
fn active_connection(fx: &Fx) -> Option<String> {
    fx.store.list_agents(&fx.project).unwrap()[0]
        .connection
        .as_ref()
        .map(|connection| connection.id.clone())
}

/// The tool of the agent a card is assigned to.
fn task_agent_tool(fx: &Fx, task: i64) -> Option<String> {
    let agent_id = fx.store.task(&fx.project, task).unwrap().agent_id?;
    fx.store
        .list_agents(&fx.project)
        .unwrap()
        .into_iter()
        .find(|agent| agent.id == agent_id)
        .and_then(|agent| agent.tool)
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Alpha", t0()).unwrap().id;
    Fx {
        _root: root,
        store,
        project,
    }
}

impl Fx {
    fn doing_task(&self) -> i64 {
        let id = self
            .store
            .create_task(
                &self.project,
                NewTask {
                    title: "work".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                t0(),
            )
            .unwrap()
            .id;
        // Every AI task starts with the first agent with the execution role; these tests work
        // with the first agent they registered, so the card is given to it before it starts.
        if self
            .store
            .task(&self.project, id)
            .unwrap()
            .agent_id
            .as_deref()
            != Some("A-1")
        {
            self.store
                .assign_task_agent(
                    &self.project,
                    id,
                    Some("A-1"),
                    &board_core::system::runs::state::overlay_tasks,
                    t0(),
                )
                .unwrap();
        }
        self.store
            .move_work_task_for_user(&self.project, id, Column::Doing, ctx(Actor::Human), t0())
            .unwrap();
        id
    }

    /// Open the board's connection for `agent`, replacing the one it had.
    fn connect(&self, agent: &str, at: DateTime<Utc>) -> Result<String, CliError> {
        let connected = self.store.open_board_connection(
            &self.project,
            agent,
            "claude-code",
            "board run",
            at,
        )?;
        Ok(connected.secret)
    }

    /// End the connection a secret belongs to, as the board does when its run ends.
    fn disconnect(&self, secret: &str, at: DateTime<Utc>) -> Vec<i64> {
        let verified = self
            .store
            .verify_connection(&self.project, secret, at)
            .unwrap();
        self.store
            .revoke_board_connection(&self.project, &verified.connection_id, at)
            .unwrap()
    }

    fn run(&self, id: i64, secret: &str, at: DateTime<Utc>) -> Result<(), CliError> {
        self.store
            .set_agent_status_connected(
                &self.project,
                id,
                RunState::Running,
                ctx(Actor::Ai),
                secret,
                at,
            )
            .map(|_| ())
    }
}

#[test]
fn a_rename_and_a_role_edit_keep_the_agent_id_on_cards() {
    let fx = fx();
    let agent = fx
        .store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    assert_eq!(agent.id, "A-1");
    let id = fx.doing_task();
    fx.store
        .assign_task_agent(
            &fx.project,
            id,
            Some("A-1"),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    let renamed = fx
        .store
        .update_agent(
            &fx.project,
            "A-1",
            Some("Screens"),
            Some(AgentRoles::BOTH),
            None,
            None,
        )
        .unwrap();
    assert_eq!(
        (renamed.id.as_str(), renamed.name.as_str()),
        ("A-1", "Screens")
    );
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.agent_id.as_deref(), Some("A-1"));
    // The number is never reused, and a live name is unique.
    assert!(matches!(
        fx.store
            .register_agent(&fx.project, "Screens", AgentRoles::NONE, None, t0()),
        Err(CliError::AgentNameTaken { .. })
    ));
    assert_eq!(
        fx.store
            .register_agent(&fx.project, "CLI", AgentRoles::NONE, None, t0())
            .unwrap()
            .id,
        // The AI task created no agent: an agent already existed, so the card waited for one
        // with the execution role until it was given A-1.
        "A-2"
    );
}

#[test]
fn an_agent_has_an_optional_tool_that_is_checked_and_can_change_alone() {
    let fx = fx();
    let none = fx
        .store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    assert_eq!(none.tool, None);
    for tool in ["codex", "claude-code"] {
        let agent = fx
            .store
            .register_agent(
                &fx.project,
                &format!("With {tool}"),
                AgentRoles::NONE,
                Some(tool),
                t0(),
            )
            .unwrap();
        assert_eq!(agent.tool.as_deref(), Some(tool));
    }
    for bad in ["unknown", "Codex", "claude_code", ""] {
        assert!(matches!(
            fx.store.register_agent(&fx.project, "Bad", AgentRoles::NONE, Some(bad), t0()),
            Err(CliError::InvalidValue { field, .. }) if field == "tool"
        ));
        assert!(matches!(
            fx.store.update_agent(&fx.project, &none.id, None, None, Some(bad), None),
            Err(CliError::InvalidValue { field, .. }) if field == "tool"
        ));
    }
    // Only the tool changes; the name and role stay, and a later edit keeps the tool.
    let changed = fx
        .store
        .update_agent(&fx.project, &none.id, None, None, Some("claude-code"), None)
        .unwrap();
    assert_eq!(
        (
            changed.name.as_str(),
            changed.roles,
            changed.tool.as_deref()
        ),
        ("Screen", AgentRoles::NONE, Some("claude-code"))
    );
    let renamed = fx
        .store
        .update_agent(&fx.project, &none.id, Some("Screens"), None, None, None)
        .unwrap();
    assert_eq!(renamed.tool.as_deref(), Some("claude-code"));
    let listed = fx.store.list_agents(&fx.project).unwrap();
    assert_eq!(listed[0].tool.as_deref(), Some("claude-code"));
}

#[test]
fn an_agents_file_written_before_the_tool_field_still_loads() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let path = fx
        ._root
        .path()
        .join("shared/projects")
        .join(fx.project.as_str())
        .join("agents.json");
    let text = task_record::read_to_string(&path).unwrap();
    // A file with no tool has no `tool` key at all, and stays at format version 1.
    assert!(!text.contains("\"tool\""));
    assert!(text.contains("\"formatVersion\": 1"));
    let agents = fx.store.list_agents(&fx.project).unwrap();
    assert_eq!(agents[0].name, "Screen");
    assert_eq!(agents[0].tool, None);
    fx.store
        .update_agent(&fx.project, "A-1", None, None, Some("codex"), None)
        .unwrap();
    assert!(
        task_record::read_to_string(&path)
            .unwrap()
            .contains("\"tool\": \"codex\"")
    );
}

#[test]
fn a_connection_runs_a_free_card_and_claims_it() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let secret = fx.connect("A-1", t0()).unwrap();
    let id = fx.doing_task();
    fx.run(id, &secret, t0()).unwrap();
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.agent_status, RunState::Running);
    assert_eq!(task.agent_id.as_deref(), Some("A-1"));
    assert!(task.run_connection_id.is_some());
    assert_eq!(task.assignment_generation, 2);
}

#[test]
fn a_claimed_name_a_made_up_secret_and_a_human_claim_grant_nothing() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    fx.store
        .register_agent(&fx.project, "CLI", AgentRoles::NONE, None, t0())
        .unwrap();
    let screen = fx.connect("A-1", t0()).unwrap();
    let cli = fx.connect("A-2", t0()).unwrap();
    let id = fx.doing_task();
    fx.run(id, &screen, t0()).unwrap();
    let before = fx.store.task(&fx.project, id).unwrap();
    // Another agent's connection cannot touch the card.
    assert!(matches!(
        fx.run(id, &cli, t0()),
        Err(CliError::NotAssignee { .. })
    ));
    // A secret nobody issued is not a connection, whatever the session says it is.
    assert!(matches!(
        fx.run(id, "conn_0000", t0()),
        Err(CliError::NotConnected)
    ));
    assert!(matches!(fx.run(id, "", t0()), Err(CliError::NotConnected)));
    assert_eq!(fx.store.task(&fx.project, id).unwrap(), before);
}

#[test]
fn a_session_that_never_reports_back_counts_as_waiting_after_a_fixed_time() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let secret = fx.connect("A-1", t0()).unwrap();
    let id = fx.doing_task();
    fx.run(id, &secret, t0()).unwrap();
    let almost = t0() + Duration::seconds(STALE_RUN_SECONDS - 60);
    assert!(
        fx.store
            .release_stale_runs(&fx.project, almost)
            .unwrap()
            .is_empty()
    );
    let quiet = t0() + Duration::seconds(STALE_RUN_SECONDS + 60);
    assert_eq!(
        fx.store.release_stale_runs(&fx.project, quiet).unwrap(),
        vec![id]
    );
    assert_eq!(
        fx.store.task(&fx.project, id).unwrap().agent_status,
        RunState::Paused
    );
}

#[test]
fn activity_keeps_a_running_task_running() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let secret = fx.connect("A-1", t0()).unwrap();
    let id = fx.doing_task();
    fx.run(id, &secret, t0()).unwrap();
    let later = t0() + Duration::seconds(STALE_RUN_SECONDS - 60);
    // Any command of the session records activity.
    fx.store
        .verify_connection(&fx.project, &secret, later)
        .unwrap();
    let check = later + Duration::seconds(STALE_RUN_SECONDS - 60);
    assert!(
        fx.store
            .release_stale_runs(&fx.project, check)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn an_agent_with_a_doing_card_or_a_connection_cannot_be_deleted() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let secret = fx.connect("A-1", t0()).unwrap();
    assert!(matches!(
        fx.store.archive_agent(
            &fx.project,
            "A-1",
            &board_core::system::runs::state::overlay_tasks,
            t0()
        ),
        Err(CliError::AgentInUse { .. })
    ));
    // After the user switches it away and nothing is Doing, an unconnected agent can go.
    fx.store
        .register_agent(&fx.project, "CLI", AgentRoles::NONE, None, t0())
        .unwrap();
    fx.store
        .archive_agent(
            &fx.project,
            "A-2",
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    let _ = secret;
    assert!(matches!(
        fx.connect("A-2", t0()),
        Err(CliError::AgentNotFound { .. })
    ));
}

#[test]
fn a_task_json_without_the_new_fields_is_not_read() {
    let fx = fx();
    let id = fx.doing_task();
    let path = fx
        ._root
        .path()
        .join("shared/projects")
        .join(fx.project.as_str())
        .join("tasks")
        .join(id.to_string())
        .join("task.json");
    let text = task_record::read_to_string(&path)
        .unwrap()
        .replace("\"formatVersion\": 3", "\"formatVersion\": 2");
    task_record::write(&path, text).unwrap();
    assert!(fx.store.task(&fx.project, id).is_err());
}

#[test]
fn an_unreadable_task_stops_the_deletion_of_an_agent() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let id = fx.doing_task();
    let path = fx
        ._root
        .path()
        .join("shared/projects")
        .join(fx.project.as_str())
        .join("tasks")
        .join(id.to_string())
        .join("task.json");
    task_record::write(&path, "{").unwrap();
    assert!(
        fx.store
            .archive_agent(
                &fx.project,
                "A-1",
                &board_core::system::runs::state::overlay_tasks,
                t0()
            )
            .is_err()
    );
    assert!(fx.connect("A-1", t0()).is_ok());
}

#[test]
fn a_run_state_without_a_connection_is_refused_for_the_default_agent() {
    let fx = fx();
    let id = fx.doing_task();
    let before = fx.store.task(&fx.project, id).unwrap();
    let refused = fx.store.set_agent_status_unconnected(
        &fx.project,
        id,
        RunState::Running,
        ctx(Actor::Ai),
        t0(),
    );
    assert!(matches!(refused, Err(CliError::NotConnected)));
    let human = fx.store.set_agent_status_unconnected(
        &fx.project,
        id,
        RunState::Running,
        ctx(Actor::Human),
        t0(),
    );
    assert!(matches!(human, Err(CliError::HumanOnly { .. })));
    let after = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(after.agent_status, before.agent_status);
    assert_eq!(after.run_connection_id, before.run_connection_id);
    assert_eq!(after.history, before.history);
}

fn session_cmd(home: &std::path::Path, session: &str, args: &[&str]) -> std::process::Command {
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_agboard"));
    c.env("AGBOARD_AUTOSTART", "0")
        .env("AGBOARD_HOME", home)
        .env("CLAUDE_CODE_SESSION_ID", session)
        .env_remove("AGBOARD_CONNECTION_SECRET")
        .current_dir(home)
        .args(args)
        .stdin(std::process::Stdio::null());
    c
}

#[test]
fn cli_runs_and_resumes_the_default_agents_card_on_its_connection() {
    let fx = fx();
    let id = fx.doing_task();
    let secret = fx.connect("A-1", Utc::now()).unwrap();
    let connection = fx
        .store
        .verify_connection(&fx.project, &secret, Utc::now())
        .unwrap();
    let run = |args: &[&str]| {
        let output = session_cmd(fx._root.path(), "session-1", args)
            .env("AGBOARD_CONNECTION_SECRET", &secret)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    };
    let task = || fx.store.task(&fx.project, id).unwrap();
    run(&[
        "--project",
        "Alpha",
        "state",
        &id.to_string(),
        "running",
        "--actor",
        "ai",
    ]);
    assert_eq!(
        task().run_connection_id.as_ref(),
        Some(&connection.connection_id)
    );

    let question = qa::ask(
        &fx.store,
        &fx.project,
        &[id],
        "Which way?",
        &[("a", "A"), ("b", "B")],
    );
    assert_eq!(task().agent_status, RunState::Paused);
    qa::answer(&fx.store, &fx.project, &question.id, Some("a"), None);
    run(&[
        "--project",
        "Alpha",
        "message",
        "accept",
        &question.id,
        "--actor",
        "ai",
    ]);
    assert_eq!(task().agent_status, RunState::Running);
    assert_eq!(
        task().run_connection_id.as_ref(),
        Some(&connection.connection_id)
    );

    let paused = fx.disconnect(&secret, Utc::now());
    assert_eq!(paused, vec![id]);
    assert_eq!(task().agent_status, RunState::Paused);
}

impl Fx {
    /// A card of a registered agent that is paused on one open question, and the answer given.
    fn paused_on_an_answered_question(&self, secret: &str) -> i64 {
        let id = self.doing_task();
        self.run(id, secret, t0()).unwrap();
        qa::ask(
            &self.store,
            &self.project,
            &[id],
            "Which way?",
            &[("a", "A"), ("b", "B")],
        );
        assert_eq!(
            self.store.task(&self.project, id).unwrap().agent_status,
            RunState::Paused
        );
        qa::answer(&self.store, &self.project, "Q-1", Some("a"), None);
        id
    }

    fn accept_the_answer(&self) {
        self.store
            .accept_message(&self.project, "Q-1", Actor::Ai, t0())
            .unwrap();
    }
}

#[test]
fn a_registered_agents_card_stays_paused_after_the_last_answer_without_a_connection() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let secret = fx.connect("A-1", t0()).unwrap();
    let id = fx.paused_on_an_answered_question(&secret);
    fx.disconnect(&secret, t0());
    fx.accept_the_answer();
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.agent_status, RunState::Paused);
    assert!(
        !task.history.iter().any(|e| e.reason.starts_with("Resumed")),
        "{:?}",
        task.history
    );
}

#[test]
fn a_registered_agents_card_resumes_on_its_connection_after_the_last_answer() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let secret = fx.connect("A-1", t0()).unwrap();
    let id = fx.paused_on_an_answered_question(&secret);
    fx.accept_the_answer();
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.agent_status, RunState::Running);
    assert!(task.run_connection_id.is_some());
}

#[test]
fn a_default_agent_card_stays_paused_after_the_last_answer_without_a_connection() {
    let fx = fx();
    let id = fx.doing_task();
    fx.store
        .set_agent_status(&fx.project, id, RunState::Running, ctx(Actor::Ai), t0())
        .unwrap();
    qa::ask(
        &fx.store,
        &fx.project,
        &[id],
        "Which way?",
        &[("a", "A"), ("b", "B")],
    );
    qa::answer(&fx.store, &fx.project, "Q-1", Some("a"), None);
    fx.accept_the_answer();
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.agent_status, RunState::Paused);
    assert_eq!(task.run_connection_id, None);
    assert!(
        !task
            .history
            .iter()
            .any(|entry| entry.reason.starts_with("Resumed"))
    );
}

#[test]
fn an_agent_edit_with_an_unreadable_connection_registry_is_not_saved() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let path = fx
        ._root
        .path()
        .join("shared/projects")
        .join(fx.project.as_str())
        .join(".internal")
        .join("connections.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    task_record::write(&path, "{").unwrap();
    assert!(
        fx.store
            .update_agent(&fx.project, "A-1", Some("Renamed"), None, None, None)
            .is_err()
    );
    task_record::remove_file(&path).unwrap();
    let agents = fx.store.list_agents(&fx.project).unwrap();
    assert_eq!(agents[0].name, "Screen");
}

#[test]
fn a_card_of_an_archived_agent_cannot_enter_doing_until_it_is_reassigned() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    fx.store
        .register_agent(&fx.project, "CLI", AgentRoles::NONE, None, t0())
        .unwrap();
    let id = fx
        .store
        .create_task(
            &fx.project,
            NewTask {
                title: "work".into(),
                description:
                    "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n"
                        .into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            t0(),
        )
        .unwrap()
        .id;
    fx.store
        .move_work_task_for_user(&fx.project, id, Column::Todo, ctx(Actor::Human), t0())
        .ok();
    fx.store
        .assign_task_agent(
            &fx.project,
            id,
            Some("A-1"),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    fx.store
        .archive_agent(
            &fx.project,
            "A-1",
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    assert!(matches!(
        fx.store
            .move_work_task_for_user(&fx.project, id, Column::Doing, ctx(Actor::Human), t0()),
        Err(CliError::AgentNotFound { .. })
    ));
    fx.store
        .assign_task_agent(
            &fx.project,
            id,
            Some("A-2"),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    fx.store
        .move_work_task_for_user(&fx.project, id, Column::Doing, ctx(Actor::Human), t0())
        .unwrap();
}

#[test]
fn a_secretless_request_for_the_state_a_connected_card_is_in_changes_nothing() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let secret = fx.connect("A-1", t0()).unwrap();
    let id = fx.doing_task();
    fx.run(id, &secret, t0()).unwrap();
    let again = fx
        .store
        .set_agent_status(&fx.project, id, RunState::Running, ctx(Actor::Human), t0())
        .unwrap();
    assert!(!again.changed);
    assert!(
        fx.store
            .task(&fx.project, id)
            .unwrap()
            .run_connection_id
            .is_some()
    );
}

#[test]
fn an_answer_does_not_resume_a_card_on_a_stale_connection() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let secret = fx.connect("A-1", t0()).unwrap();
    let id = fx.paused_on_an_answered_question(&secret);
    // The connection shows no activity for longer than the stale limit.
    let late =
        t0() + chrono::Duration::seconds(board_core::business::store::STALE_RUN_SECONDS + 60);
    fx.store
        .accept_message(&fx.project, "Q-1", Actor::Ai, late)
        .unwrap();
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.agent_status, RunState::Paused);
    assert!(!task.history.iter().any(|e| e.reason.starts_with("Resumed")));
}

#[test]
fn a_task_resolves_to_the_tool_of_its_agent() {
    let fx = fx();
    let add = |title: &str| {
        fx.store
            .create_task(
                &fx.project,
                NewTask {
                    title: title.into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                t0(),
            )
            .unwrap()
            .id
    };
    let first = add("first");
    // The default agent was created with the first AI task and has no tool.
    assert_eq!(task_agent_tool(&fx, first), None);
    let coder = fx
        .store
        .register_agent(
            &fx.project,
            "Coder",
            AgentRoles::NONE,
            Some("claude-code"),
            t0(),
        )
        .unwrap();
    fx.store
        .assign_task_agent(
            &fx.project,
            first,
            Some(&coder.id),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    assert_eq!(task_agent_tool(&fx, first).as_deref(), Some("claude-code"));
    // Changing the agent's tool changes the answer for every card it holds.
    fx.store
        .update_agent(&fx.project, &coder.id, None, None, Some("codex"), None)
        .unwrap();
    assert_eq!(task_agent_tool(&fx, first).as_deref(), Some("codex"));
    // A card handed back to the default agent has no tool again.
    let second = add("second");
    assert_eq!(task_agent_tool(&fx, second), None);
}

// A running AI task whose history went quiet for 60 minutes returns to waiting (idle run).

const IDLE: i64 = board_core::business::store::IDLE_RUN_MINUTES;

impl Fx {
    fn running_task(&self) -> (i64, String) {
        self.store
            .register_agent(&self.project, "Screen", AgentRoles::NONE, None, t0())
            .unwrap();
        let secret = self.connect("A-1", t0()).unwrap();
        let id = self.doing_task();
        self.run(id, &secret, t0()).unwrap();
        (id, secret)
    }

    fn idle_reasons(&self, id: i64) -> usize {
        self.store
            .task(&self.project, id)
            .unwrap()
            .history
            .iter()
            .filter(|e| e.reason.contains("No history was recorded for 60 minutes"))
            .count()
    }
}

#[test]
fn a_running_task_with_no_history_for_the_limit_returns_to_waiting_once() {
    let fx = fx();
    let (id, _secret) = fx.running_task();
    let almost = t0() + Duration::minutes(IDLE) - Duration::seconds(1);
    assert!(
        fx.store
            .release_idle_runs(&fx.project, almost)
            .unwrap()
            .is_empty()
    );
    let due = t0() + Duration::minutes(IDLE);
    assert_eq!(
        fx.store.release_idle_runs(&fx.project, due).unwrap(),
        vec![id]
    );
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.agent_status, RunState::Paused);
    assert_eq!(task.task_status, Column::Doing);
    assert_eq!(fx.idle_reasons(id), 1);
    // A second sweep, even much later, records nothing more.
    let later = due + Duration::minutes(500);
    assert!(
        fx.store
            .release_idle_runs(&fx.project, later)
            .unwrap()
            .is_empty()
    );
    assert_eq!(fx.idle_reasons(id), 1);
}

#[test]
fn a_history_entry_restarts_the_idle_clock() {
    let fx = fx();
    let (id, _secret) = fx.running_task();
    let note = t0() + Duration::minutes(50);
    fx.store
        .add_history(&fx.project, id, Some("progress"), note)
        .unwrap();
    let check = t0() + Duration::minutes(IDLE + 5);
    assert!(
        fx.store
            .release_idle_runs(&fx.project, check)
            .unwrap()
            .is_empty()
    );
    let due = note + Duration::minutes(IDLE);
    assert_eq!(
        fx.store.release_idle_runs(&fx.project, due).unwrap(),
        vec![id]
    );
}

#[test]
fn a_restart_still_judges_the_elapsed_time() {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    let store = FileStore::open(&shared);
    let project = store.create_project("Alpha", t0()).unwrap().id;
    let fx = Fx {
        _root: root,
        store,
        project,
    };
    let (id, _secret) = fx.running_task();
    // The board stops and starts again: a new store over the same folder, no memory carried over.
    let reopened = FileStore::open(&shared);
    let due = t0() + Duration::minutes(IDLE + 1);
    assert_eq!(
        reopened.release_idle_runs(&fx.project, due).unwrap(),
        vec![id]
    );
    assert_eq!(
        reopened.task(&fx.project, id).unwrap().agent_status,
        RunState::Paused
    );
}

#[test]
fn a_task_that_is_waiting_or_was_handed_over_is_left_alone() {
    let fx = fx();
    let (asked, secret) = fx.running_task();
    // Waiting for an answer: the question paused it.
    qa::ask(
        &fx.store,
        &fx.project,
        &[asked],
        "Which way?",
        &[("a", "A"), ("b", "B")],
    );
    // Given to another agent just before the limit: the hand-over pauses it.
    fx.store
        .register_agent(&fx.project, "CLI", AgentRoles::NONE, None, t0())
        .unwrap();
    let moved = fx.doing_task();
    fx.run(moved, &secret, t0()).unwrap();
    let handed = t0() + Duration::minutes(IDLE - 1);
    fx.store
        .assign_task_agent(
            &fx.project,
            moved,
            Some("A-2"),
            &board_core::system::runs::state::overlay_tasks,
            handed,
        )
        .unwrap();
    let check = t0() + Duration::minutes(IDLE * 3);
    let released = fx.store.release_idle_runs(&fx.project, check).unwrap();
    assert!(released.is_empty(), "{released:?}");
    assert_eq!(fx.idle_reasons(asked), 0);
    assert_eq!(fx.idle_reasons(moved), 0);
}

#[test]
fn a_history_entry_saved_before_the_check_wins_and_a_late_note_changes_nothing() {
    let fx = fx();
    let (id, secret) = fx.running_task();
    // The note lands just before the sweep: the sweep reads it under the lock and keeps running.
    let due = t0() + Duration::minutes(IDLE);
    fx.store
        .add_history(&fx.project, id, Some("late progress"), due)
        .unwrap();
    assert!(
        fx.store
            .release_idle_runs(&fx.project, due)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        fx.store.task(&fx.project, id).unwrap().agent_status,
        RunState::Running
    );
    // After the release, a late note from the old run adds a line but does not release again,
    // and a resume starts a fresh clock from its own start time.
    let gone = due + Duration::minutes(IDLE);
    assert_eq!(
        fx.store.release_idle_runs(&fx.project, gone).unwrap(),
        vec![id]
    );
    fx.store
        .add_history(&fx.project, id, Some("old run note"), gone)
        .unwrap();
    assert!(
        fx.store
            .release_idle_runs(&fx.project, gone + Duration::minutes(IDLE * 2))
            .unwrap()
            .is_empty()
    );
    assert_eq!(fx.idle_reasons(id), 1);
    let again = gone + Duration::minutes(10);
    fx.run(id, &secret, again).unwrap();
    assert!(
        fx.store
            .release_idle_runs(&fx.project, again + Duration::minutes(IDLE - 1))
            .unwrap()
            .is_empty()
    );
}

fn orchestrator_input(key: &str) -> NewOrchestrator<'_> {
    NewOrchestrator {
        tool: "claude-code",
        session_label: "chat",
        session_key: key,
        working_folder: "work",
        process_pid: 4242,
        process_fingerprint: "4242:1",
    }
}

#[test]
fn an_orchestrator_is_never_the_agents_connection() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let orch = fx
        .store
        .open_orchestrator_connection(&fx.project, &orchestrator_input("chat-1"), t0())
        .unwrap();
    assert_eq!(active_connection(&fx), None);
    assert!(
        fx.store.list_agents(&fx.project).unwrap()[0]
            .connection
            .is_none()
    );
    // With only an orchestrator connected, the agent can still be deleted.
    let agent_secret = fx.connect("A-1", t0()).unwrap();
    let agent_view = fx.store.list_agents(&fx.project).unwrap()[0]
        .connection
        .clone()
        .unwrap();
    assert_eq!(agent_view.role, ConnectionRole::Agent);
    assert_eq!(agent_view.agent_id.as_deref(), Some("A-1"));
    assert_eq!(active_connection(&fx), Some(agent_view.id.clone()));
    // Neither connection replaces the other.
    let again = fx
        .store
        .open_orchestrator_connection(&fx.project, &orchestrator_input("chat-2"), t0())
        .unwrap();
    assert_eq!(active_connection(&fx), Some(agent_view.id));
    let verified = fx
        .store
        .verify_connection(&fx.project, &agent_secret, t0())
        .unwrap();
    assert_eq!(verified.role, ConnectionRole::Agent);
    assert_eq!(verified.agent_id.as_deref(), Some("A-1"));
    for secret in [&orch.secret, &again.secret] {
        let verified = fx
            .store
            .verify_connection(&fx.project, secret, t0())
            .unwrap();
        assert_eq!(verified.role, ConnectionRole::Orchestrator);
        assert_eq!(verified.agent_id, None);
    }
}

#[test]
fn a_connection_view_names_its_role() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let agent = fx
        .store
        .open_board_connection(&fx.project, "A-1", "codex", "run", t0())
        .unwrap();
    let json = serde_json::to_value(&agent.connection).unwrap();
    assert_eq!(json["role"], "agent");
    assert_eq!(json["agentId"], "A-1");
    let orch = fx
        .store
        .open_orchestrator_connection(&fx.project, &orchestrator_input("chat-1"), t0())
        .unwrap();
    let json = serde_json::to_value(&orch.connection).unwrap();
    assert_eq!(json["role"], "orchestrator");
    assert!(json["agentId"].is_null());
    assert!(json.get("secretDigest").is_none());
}

#[test]
fn a_quiet_orchestrator_releases_nothing_and_holds_no_run() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    let orch = fx
        .store
        .open_orchestrator_connection(&fx.project, &orchestrator_input("chat-1"), t0())
        .unwrap();
    let id = fx.doing_task();
    fx.run(id, &orch.secret, t0()).unwrap();
    let task = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(task.agent_status, RunState::Running);
    assert_eq!(task.run_connection_id, None);
    let quiet = t0() + Duration::seconds(STALE_RUN_SECONDS + 60);
    assert!(
        fx.store
            .release_stale_runs(&fx.project, quiet)
            .unwrap()
            .is_empty()
    );
}

const PLANNING: AgentRoles = AgentRoles {
    planning: true,
    execution: false,
};
const EXECUTION: AgentRoles = AgentRoles {
    planning: false,
    execution: true,
};

fn ai_task(fx: &Fx) -> i64 {
    fx.store
        .create_task(
            &fx.project,
            NewTask {
                title: "work".into(),
                description:
                    "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n"
                        .into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            t0(),
        )
        .unwrap()
        .id
}

/// The agents the roles pick now: the first live agent with the planning role and with the
/// execution role.
fn picked(fx: &Fx) -> (Option<String>, Option<String>) {
    let agents = fx.store.list_agents(&fx.project).unwrap();
    let first = |has: fn(AgentRoles) -> bool| {
        agents
            .iter()
            .find(|a| a.archived_at.is_none() && has(a.roles))
            .map(|a| a.id.clone())
    };
    (first(|r| r.planning), first(|r| r.execution))
}

fn agents_json(fx: &Fx) -> std::path::PathBuf {
    fx._root
        .path()
        .join("shared/projects")
        .join(fx.project.as_str())
        .join("agents.json")
}

#[test]
fn the_first_live_agent_with_a_role_takes_it_and_nothing_is_stored() {
    use board_core::business::store::AgentRole;
    let fx = fx();
    let none = fx
        .store
        .register_agent(&fx.project, "Idle", AgentRoles::NONE, None, t0())
        .unwrap();
    let planner = fx
        .store
        .register_agent(&fx.project, "Planner", PLANNING, None, t0())
        .unwrap();
    let both = fx
        .store
        .register_agent(&fx.project, "Both", AgentRoles::BOTH, None, t0())
        .unwrap();
    // An agent without a role is never picked on its own.
    assert_eq!(
        picked(&fx),
        (Some(planner.id.clone()), Some(both.id.clone()))
    );
    let file = || -> board_core::business::store::AgentsFile {
        serde_json::from_str(&task_record::read_to_string(agents_json(&fx)).unwrap()).unwrap()
    };
    assert_eq!(
        file().agent_for_role(AgentRole::Planning, None).unwrap(),
        planner.id
    );
    assert_eq!(
        file().agent_for_role(AgentRole::Execution, None).unwrap(),
        both.id
    );
    // A chosen agent wins, even one without the role.
    assert_eq!(
        file()
            .agent_for_role(AgentRole::Planning, Some(&none.id))
            .unwrap(),
        none.id
    );
    // The pick follows the roles as they are now: an agent that gains a role ahead of the others
    // by ID takes it.
    fx.store
        .update_agent(&fx.project, &none.id, None, Some(EXECUTION), None, None)
        .unwrap();
    assert_eq!(
        picked(&fx),
        (Some(planner.id.clone()), Some(none.id.clone()))
    );
    let text = task_record::read_to_string(agents_json(&fx)).unwrap();
    assert!(!text.contains("default"), "{text}");
    let json = serde_json::to_value(&planner).unwrap();
    assert!(json.get("isPlanningDefault").is_none() && json.get("isExecutionDefault").is_none());
}

#[test]
fn any_role_can_be_taken_from_any_agent_and_any_agent_can_be_deleted() {
    use board_core::business::store::AgentRole;
    let fx = fx();
    let first = fx
        .store
        .register_agent(&fx.project, "First", AgentRoles::BOTH, None, t0())
        .unwrap();
    let other = fx
        .store
        .register_agent(&fx.project, "Other", AgentRoles::BOTH, None, t0())
        .unwrap();
    // Taking the roles from the agent that has been picked is not refused; the next agent with
    // the role takes over.
    fx.store
        .update_agent(&fx.project, &first.id, None, Some(EXECUTION), None, None)
        .unwrap();
    assert_eq!(
        picked(&fx),
        (Some(other.id.clone()), Some(first.id.clone()))
    );
    fx.store
        .update_agent(
            &fx.project,
            &first.id,
            None,
            Some(AgentRoles::NONE),
            None,
            None,
        )
        .unwrap();
    assert_eq!(
        picked(&fx),
        (Some(other.id.clone()), Some(other.id.clone()))
    );
    // Deleting the only agent with the roles is not refused either; then no agent has them.
    fx.store
        .update_agent(
            &fx.project,
            &first.id,
            None,
            Some(AgentRoles::BOTH),
            None,
            None,
        )
        .unwrap();
    fx.store
        .archive_agent(
            &fx.project,
            &first.id,
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    fx.store
        .archive_agent(
            &fx.project,
            &other.id,
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    assert_eq!(picked(&fx), (None, None));
    let file: board_core::business::store::AgentsFile =
        serde_json::from_str(&task_record::read_to_string(agents_json(&fx)).unwrap()).unwrap();
    assert!(matches!(
        file.agent_for_role(AgentRole::Planning, None),
        Err(CliError::NoAgentForRole { role }) if role == "planning"
    ));
}

#[test]
fn a_card_without_an_agent_runs_with_the_first_execution_agent_and_an_assigned_card_keeps_its_own()
{
    let fx = fx();
    let loose = ai_task(&fx);
    let kept = ai_task(&fx);
    let first = fx.store.list_agents(&fx.project).unwrap().remove(0);
    let other = fx
        .store
        .register_agent(&fx.project, "Runner", EXECUTION, None, t0())
        .unwrap();
    // A card file that names no agent.
    let dir = board_core::business::store::layout::task_dir(
        &fx._root
            .path()
            .join("shared/projects")
            .join(fx.project.as_str()),
        loose,
    );
    let path = board_core::business::store::layout::task_json(&dir);
    let mut task: serde_json::Value =
        serde_json::from_str(&task_record::read_to_string(&path).unwrap()).unwrap();
    task.as_object_mut().unwrap().remove("agentId");
    task_record::write(&path, serde_json::to_string_pretty(&task).unwrap()).unwrap();

    let agent_of = |id: i64| fx.store.task(&fx.project, id).unwrap().agent_id;
    assert_eq!(agent_of(loose), Some(first.id.clone()));
    // The first agent loses the execution role, so the next one by ID runs the card.
    fx.store
        .update_agent(&fx.project, &first.id, None, Some(PLANNING), None, None)
        .unwrap();
    assert_eq!(agent_of(loose), Some(other.id.clone()));
    assert_eq!(agent_of(kept), Some(first.id.clone()));
    let snapshot = fx.store.snapshot(&fx.project).unwrap();
    let in_snapshot = |id: i64| {
        snapshot
            .tasks
            .iter()
            .find(|t| t.id == id)
            .unwrap()
            .agent_id
            .clone()
    };
    assert_eq!(in_snapshot(loose), Some(other.id.clone()));
    assert_eq!(in_snapshot(kept), Some(first.id.clone()));
    // A new AI card starts with the first agent with the execution role.
    assert_eq!(agent_of(ai_task(&fx)), Some(other.id.clone()));
    // With agents but none with the execution role, a new AI card has no agent, and no agent is
    // created for it.
    fx.store
        .update_agent(
            &fx.project,
            &other.id,
            None,
            Some(AgentRoles::NONE),
            None,
            None,
        )
        .unwrap();
    let before = fx.store.list_agents(&fx.project).unwrap().len();
    assert_eq!(agent_of(ai_task(&fx)), None);
    assert_eq!(fx.store.list_agents(&fx.project).unwrap().len(), before);
}

#[test]
fn a_project_without_an_agent_with_the_planning_role_has_no_planner() {
    use board_core::business::store::PlanningAgent;
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Runner", EXECUTION, Some("codex"), t0())
        .unwrap();
    assert!(matches!(
        fx.store.planning_agent(&fx.project),
        Err(CliError::NoAgentForRole { role }) if role == "planning"
    ));
    let planner = fx
        .store
        .register_agent(&fx.project, "Planner", PLANNING, Some("claude-code"), t0())
        .unwrap();
    assert_eq!(
        fx.store.planning_agent(&fx.project).unwrap(),
        PlanningAgent::Ready {
            agent_id: planner.id,
            tool: "claude-code".into()
        }
    );
}

#[test]
fn an_agents_file_in_the_old_shape_is_refused_as_invalid() {
    let fx = fx();
    fx.store
        .register_agent(&fx.project, "Screen", AgentRoles::NONE, None, t0())
        .unwrap();
    task_record::write(
        agents_json(&fx),
        r#"{"formatVersion":1,"nextAgentId":2,"agents":[{"id":"A-1","name":"Screen","role":"UI","createdAt":"2026-11-24T09:00:00Z","archivedAt":null,"isDefault":true}]}"#,
    )
    .unwrap();
    match fx.store.list_agents(&fx.project) {
        Err(CliError::FileInvalid { reason, .. }) => assert!(reason.contains("role"), "{reason}"),
        other => panic!("expected an invalid file, got {other:?}"),
    }
}

/// Save the board language as the settings page does, in the data area that holds `shared`.
fn save_language(fx: &Fx, locale: &str) {
    let home = fx.store.shared_dir().parent().unwrap();
    documents::put_for_test(
        &documents::database_in(home),
        "preferences",
        &format!(
            r#"{{"formatVersion":1,"revision":1,"locale":"{locale}","theme":{{"mode":"light","accent":"blue"}}}}"#
        ),
    );
}

fn last_reason(fx: &Fx, id: i64) -> String {
    let task = fx.store.task(&fx.project, id).unwrap();
    task.history.last().unwrap().reason.clone()
}

#[test]
fn the_board_writes_the_pause_of_a_run_in_the_saved_language() {
    let fx = fx();
    save_language(&fx, "ja");
    let (idle, _secret) = fx.running_task();
    let due = t0() + Duration::minutes(IDLE);
    assert_eq!(
        fx.store.release_idle_runs(&fx.project, due).unwrap(),
        vec![idle]
    );
    assert_eq!(
        last_reason(&fx, idle),
        "60分間履歴の記録がなかったため、タスクを待機にしました。"
    );

    let fx = self::fx();
    save_language(&fx, "ja");
    let (ended, secret) = fx.running_task();
    assert_eq!(fx.disconnect(&secret, due), vec![ended]);
    assert_eq!(
        last_reason(&fx, ended),
        "ボードのセッションが終わったため、タスクを待機にしました。"
    );
}

#[test]
fn the_board_writes_the_pause_of_a_run_in_english_when_english_is_saved() {
    let fx = fx();
    save_language(&fx, "en");
    let (id, secret) = fx.running_task();
    assert_eq!(fx.disconnect(&secret, t0()), vec![id]);
    assert_eq!(
        last_reason(&fx, id),
        "The board's session ended; the task is waiting."
    );
}

#[path = "support/task_record.rs"]
mod task_record;
