//! The write guard (AC-1 to AC-3 of the task protection): every AI task has an agent, and from
//! Doing onward only a session connected as that agent can change it.

use board_core::business::decisions::{AskInput, AskQuestion};
use board_core::business::results::ResultInput;
use board_core::business::store::session_secret::load_secret;
use board_core::business::store::{FileStore, NewOrchestrator, enter_session_writes};
use board_core::domain::{
    Actor, Assignee, AttachmentInput, ChangeContext, Column, NewTask, ProjectId, ResultKind,
    RunState,
};
use board_core::error::CliError;
use chrono::{DateTime, TimeZone, Utc};
use std::sync::Mutex;

static SESSION_ENV_LOCK: Mutex<()> = Mutex::new(());

#[path = "common/mod.rs"]
mod common;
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
    root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Alpha", t0()).unwrap().id;
    Fx {
        root,
        store,
        project,
    }
}

impl Fx {
    fn task(&self, assignee: Assignee) -> i64 {
        self.store
            .create_task(
                &self.project,
                NewTask {
                    title: "作業".into(),
                    description: if assignee == Assignee::Ai {
                        "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n"
                            .into()
                    } else {
                        String::new()
                    },
                    assignee,
                    actor: Actor::Human,
                    draft: None,
                },
                t0(),
            )
            .unwrap()
            .id
    }

    fn connect(&self, agent: &str) -> String {
        self.store
            .open_board_connection(&self.project, agent, "claude-code", "claude:1", t0())
            .unwrap()
            .secret
    }

    fn history_len(&self, id: i64) -> usize {
        self.store.task(&self.project, id).unwrap().history.len()
    }

    fn image_files(&self) -> usize {
        fn count(dir: &std::path::Path) -> usize {
            std::fs::read_dir(dir)
                .map(|entries| {
                    entries
                        .flatten()
                        .map(|e| {
                            let p = e.path();
                            if p.is_dir() {
                                count(&p)
                            } else {
                                usize::from(p.extension().is_some_and(|x| x == "png"))
                            }
                        })
                        .sum()
                })
                .unwrap_or(0)
        }
        count(self.root.path())
    }
}

fn input() -> ResultInput {
    ResultInput {
        kind: ResultKind::Progress,
        title: Some("Done a part".into()),
        summary: "A part is done.".into(),
        link: None,
        images: Vec::new(),
        key: None,
        published: None,
        plan: None,
    }
}

#[test]
fn every_ai_task_gets_the_first_agent_and_a_person_task_gets_none() {
    let fx = fx();
    let ai = fx.task(Assignee::Ai);
    let human = fx.task(Assignee::Human);
    let ai2 = fx.task(Assignee::Ai);
    let agents = fx.store.list_agents(&fx.project).unwrap();
    assert_eq!(agents.len(), 1);
    assert_eq!(
        agents[0].roles,
        board_core::business::store::AgentRoles::BOTH
    );
    assert_eq!(agents[0].name, "エージェント");
    let id = agents[0].id.clone();
    for task in [ai, ai2] {
        let view = fx.store.task(&fx.project, task).unwrap();
        assert_eq!(view.agent_id.as_deref(), Some(id.as_str()));
    }
    assert_eq!(fx.store.task(&fx.project, human).unwrap().agent_id, None);
    // An AI card's agent cannot be taken away, but the agent itself can be deleted.
    assert!(
        fx.store
            .assign_task_agent(
                &fx.project,
                ai,
                None,
                &board_core::system::runs::state::overlay_tasks,
                t0()
            )
            .is_err()
    );
    fx.store
        .archive_agent(
            &fx.project,
            &id,
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
}

// The connection secret comes from the process environment, so the session checks run in one
// test: they must not interleave with another test that sets it.
#[test]
fn only_the_assigned_agents_connection_may_write_from_doing_onward() {
    let _session_env = SESSION_ENV_LOCK.lock().unwrap();
    let fx = fx();
    let id = fx.task(Assignee::Ai);
    let default_agent = fx.store.list_agents(&fx.project).unwrap()[0].id.clone();
    let other = fx
        .store
        .register_agent(
            &fx.project,
            "Screen",
            board_core::business::store::AgentRoles::NONE,
            None,
            t0(),
        )
        .unwrap()
        .id;
    let default_secret = fx.connect(&default_agent);
    let other_secret = fx.connect(&other);
    let _session = enter_session_writes(load_secret);
    let as_session = |secret: Option<&str>| {
        // SAFETY: only this test sets the variable, and it runs on one thread.
        unsafe {
            match secret {
                Some(secret) => std::env::set_var("AGBOARD_CONNECTION_SECRET", secret),
                None => std::env::remove_var("AGBOARD_CONNECTION_SECRET"),
            }
        }
    };
    let to_doing = |fx: &Fx| {
        fx.store
            .move_work_task(&fx.project, id, Column::Doing, ctx(Actor::Ai), t0())
    };

    // Start and reassignment contend for the same project lock. Either the old owner starts
    // first, or reassignment wins and the old owner is refused; the final owner is always new.
    as_session(Some(&default_secret));
    drop(_session);
    for _ in 0..20 {
        let raced = fx.task(Assignee::Ai);
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let start = scope.spawn(|| {
                let _session = enter_session_writes(load_secret);
                barrier.wait();
                fx.store
                    .move_work_task(&fx.project, raced, Column::Doing, ctx(Actor::Ai), t0())
            });
            barrier.wait();
            fx.store
                .assign_task_agent(
                    &fx.project,
                    raced,
                    Some(&other),
                    &board_core::system::runs::state::overlay_tasks,
                    t0(),
                )
                .unwrap();
            let started = start.join().unwrap();
            assert!(started.is_ok() || matches!(started, Err(CliError::NotAssignee { .. })));
            let task = fx.store.task(&fx.project, raced).unwrap();
            assert_eq!(task.agent_id.as_deref(), Some(other.as_str()));
            assert_eq!(
                task.task_status,
                if started.is_ok() {
                    Column::Doing
                } else {
                    Column::Todo
                }
            );
        });
    }

    let _session = enter_session_writes(load_secret);

    fx.store.edit_task(&fx.project, id, None, Some(
        "---\nacceptance:\n  - id: AC-1\n    text: Verified\n    done: false\n---\n\nPlan.\n"
    ), t0()).unwrap();

    // A Todo plan is co-editable by any agent; starting it is the assigned agent's alone.
    as_session(Some(&other_secret));
    let other_activity = || {
        fx.store
            .list_agents(&fx.project)
            .unwrap()
            .into_iter()
            .find(|agent| agent.id == other)
            .unwrap()
            .connection
            .unwrap()
            .last_activity_at
    };
    fx.store
        .edit_task(&fx.project, id, None, Some("---\nacceptance:\n  - id: AC-1\n    text: Verified\n    done: false\n---\n\n## 概要\n\n計画\n"), t0())
        .unwrap();
    let before_refusal = other_activity();
    assert!(matches!(to_doing(&fx), Err(CliError::NotAssignee { .. })));
    assert_eq!(other_activity(), before_refusal);
    as_session(None);
    assert!(matches!(to_doing(&fx), Err(CliError::NotConnected)));
    assert_eq!(
        fx.store.task(&fx.project, id).unwrap().task_status,
        Column::Todo
    );
    as_session(Some(&default_secret));
    to_doing(&fx).unwrap();
    assert!(matches!(
        fx.store.set_agent_status_connected(
            &fx.project,
            id,
            RunState::Running,
            ctx(Actor::Ai),
            &other_secret,
            before_refusal + chrono::Duration::minutes(5),
        ),
        Err(CliError::NotAssignee { .. })
    ));
    assert_eq!(other_activity(), before_refusal);

    // The CLI checks the connection before changing the condition, including a retry.
    let check = |task_id: i64, secret: &str| {
        std::process::Command::new(env!("CARGO_BIN_EXE_agboard"))
            .args([
                "--project",
                "Alpha",
                "acceptance",
                "check",
                &task_id.to_string(),
                "AC-1",
                "--json",
            ])
            .env("AGBOARD_HOME", fx.root.path())
            .env("AGBOARD_CONNECTION_SECRET", secret)
            .env("AGBOARD_AUTOSTART", "0")
            .env("AGBOARD_OPEN_BROWSER", "0")
            .output()
            .unwrap()
    };
    assert!(!check(id, &other_secret).status.success());
    assert!(!fx.store.task(&fx.project, id).unwrap().acceptance[0].done);
    assert!(check(id, &default_secret).status.success());
    assert!(fx.store.task(&fx.project, id).unwrap().acceptance[0].done);
    assert!(!check(id, &other_secret).status.success());
    assert!(check(id, &default_secret).status.success());

    // Older cards can lack an explicit agentId; the first agent with the execution role owns them.
    let legacy = fx.task(Assignee::Ai);
    fx.store
        .edit_task(
            &fx.project,
            legacy,
            None,
            Some("---\nacceptance:\n  - id: AC-1\n    text: Verified\n    done: false\n---\n\nLegacy plan.\n"),
            t0(),
        )
        .unwrap();
    let metadata = fx
        .root
        .path()
        .join("shared/projects")
        .join(fx.project.as_str())
        .join(format!("tasks/{legacy}/task.json"));
    let omit_legacy_owner = || {
        let mut value: serde_json::Value =
            serde_json::from_slice(&task_record::read(&metadata).unwrap()).unwrap();
        value["agentId"] = serde_json::Value::Null;
        task_record::write(&metadata, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    };
    omit_legacy_owner();
    assert_eq!(
        fx.store
            .snapshot(&fx.project)
            .unwrap()
            .tasks
            .into_iter()
            .find(|task| task.id == legacy)
            .unwrap()
            .agent_id
            .as_deref(),
        Some("A-1")
    );
    as_session(None);
    assert!(matches!(
        fx.store
            .move_work_task(&fx.project, legacy, Column::Doing, ctx(Actor::Ai), t0()),
        Err(CliError::NotConnected)
    ));
    as_session(Some(&default_secret));
    fx.store
        .move_work_task(&fx.project, legacy, Column::Doing, ctx(Actor::Ai), t0())
        .unwrap();
    assert!(check(legacy, &default_secret).status.success());
    assert!(fx.store.task(&fx.project, legacy).unwrap().acceptance[0].done);
    omit_legacy_owner();
    assert!(matches!(
        fx.store.set_agent_status_connected(
            &fx.project,
            legacy,
            RunState::Running,
            ctx(Actor::Ai),
            &other_secret,
            before_refusal + chrono::Duration::minutes(5),
        ),
        Err(CliError::NotAssignee { .. })
    ));
    assert_eq!(other_activity(), before_refusal);
    fx.store
        .set_agent_status_connected(
            &fx.project,
            legacy,
            RunState::Running,
            ctx(Actor::Ai),
            &default_secret,
            t0(),
        )
        .unwrap();
    let legacy_question = qa::ask(
        &fx.store,
        &fx.project,
        &[legacy],
        "Resume the older task?",
        &[],
    );
    qa::answer(
        &fx.store,
        &fx.project,
        &legacy_question.id,
        None,
        Some("Yes."),
    );
    omit_legacy_owner();
    fx.store
        .accept_message(&fx.project, &legacy_question.id, Actor::Ai, t0())
        .unwrap();
    let resumed = fx.store.task(&fx.project, legacy).unwrap();
    assert_eq!(resumed.agent_status, RunState::Running);
    assert!(resumed.run_connection_id.is_some());

    let question = qa::ask(&fx.store, &fx.project, &[id], "Which way?", &[]);
    qa::answer(
        &fx.store,
        &fx.project,
        &question.id,
        None,
        Some("This way."),
    );
    as_session(Some(&other_secret));
    assert!(matches!(
        fx.store
            .accept_message(&fx.project, &question.id, Actor::Ai, t0()),
        Err(CliError::NotAssignee { id: task_id }) if task_id == id
    ));
    as_session(Some(&default_secret));
    fx.store
        .accept_message(&fx.project, &question.id, Actor::Ai, t0())
        .unwrap();

    // The early `message ask`/`wait` path accepts answers in a batch. An unauthorized entry
    // stays pending while an independently authorized entry in the same batch is accepted.
    let other_question = qa::ask(&fx.store, &fx.project, &[id], "Another choice?", &[]);
    qa::answer(
        &fx.store,
        &fx.project,
        &other_question.id,
        None,
        Some("Yes."),
    );
    let second_task = fx.task(Assignee::Ai);
    fx.store
        .assign_task_agent(
            &fx.project,
            second_task,
            Some(&other),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    as_session(Some(&other_secret));
    fx.store
        .move_work_task(
            &fx.project,
            second_task,
            Column::Doing,
            ctx(Actor::Ai),
            t0(),
        )
        .unwrap();
    let other_task_question = qa::ask(&fx.store, &fx.project, &[second_task], "Their choice?", &[]);
    qa::answer(
        &fx.store,
        &fx.project,
        &other_task_question.id,
        None,
        Some("No."),
    );
    let unrelated = fx.task(Assignee::Human);
    let project_dir =
        board_core::business::store::layout::project_dir(fx.store.shared_dir(), &fx.project);
    std::fs::write(
        board_core::business::store::layout::task_md(
            &board_core::business::store::layout::task_dir(&project_dir, unrelated),
        ),
        "not valid task frontmatter",
    )
    .unwrap();
    as_session(Some(&default_secret));
    let accepted = fx
        .store
        .accept_answers(
            &fx.project,
            &[other_question.id.clone(), other_task_question.id.clone()],
            t0(),
        )
        .unwrap();
    assert_eq!(accepted, vec![other_question.id.clone()]);
    assert_eq!(
        fx.store
            .message(&fx.project, &other_question.id)
            .unwrap()
            .state(),
        "closed"
    );
    assert_eq!(
        fx.store
            .message(&fx.project, &other_task_question.id)
            .unwrap()
            .state(),
        "closed"
    );
    assert!(
        fx.store
            .accept_answers(&fx.project, &[other_task_question.id], t0())
            .unwrap()
            .is_empty()
    );

    // Another and an unconnected agent leave no trace in the task, its history, or its files.
    let before = fx.history_len(id);
    let images = fx.image_files();
    for secret in [Some(other_secret.as_str()), None] {
        as_session(secret);
        let refused = |r: Result<(), CliError>| {
            assert!(matches!(
                r,
                Err(CliError::NotAssignee { .. } | CliError::NotConnected)
            ));
        };
        refused(
            fx.store
                .edit_task(&fx.project, id, None, Some("## 概要\n\n横取り\n"), t0())
                .map(drop),
        );
        refused(
            fx.store
                .add_result(&fx.project, id, input(), t0())
                .map(drop),
        );
        refused(
            fx.store
                .set_agent_status_connected(
                    &fx.project,
                    id,
                    RunState::Running,
                    ctx(Actor::Ai),
                    secret.unwrap_or("none"),
                    t0(),
                )
                .map(drop),
        );
        refused(
            fx.store
                .add_attachment(
                    &fx.project,
                    &board_core::business::store::model::AttachmentOwner::Task(id),
                    AttachmentInput {
                        id: "img-1".into(),
                        name: "a.png".into(),
                        bytes: common::png(),
                    },
                    t0(),
                )
                .map(drop),
        );
        refused(
            fx.store
                .move_work_task(&fx.project, id, Column::Done, ctx(Actor::Ai), t0())
                .map(drop),
        );
    }
    assert_eq!(fx.history_len(id), before);
    assert_eq!(fx.image_files(), images);
    assert_eq!(fx.store.task(&fx.project, id).unwrap().results.len(), 0);

    // The assigned agent can write.
    as_session(Some(&default_secret));
    fx.store.add_result(&fx.project, id, input(), t0()).unwrap();

    // A person hands the card over (the board is not a session): the former agent is refused
    // from then on, and the new one can write. Assignment and start race on one lock, so
    // only one agent's start is ever valid.
    drop(_session);
    fx.store
        .assign_task_agent(
            &fx.project,
            id,
            Some(&other),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    let _session = enter_session_writes(load_secret);
    as_session(Some(&default_secret));
    assert!(matches!(
        fx.store.add_result(&fx.project, id, input(), t0()),
        Err(CliError::NotAssignee { .. })
    ));
    as_session(Some(&other_secret));
    fx.store.add_result(&fx.project, id, input(), t0()).unwrap();
    as_session(None);
}

#[test]
fn the_first_agent_cannot_start_without_a_connection() {
    let fx = fx();
    let id = fx.task(Assignee::Ai);
    let agents = fx.store.list_agents(&fx.project).unwrap();
    assert_eq!(agents.len(), 1);
    assert!(agents[0].roles.execution);
    let before = fx.store.task(&fx.project, id).unwrap();

    let _session = enter_session_writes(load_secret);
    assert!(matches!(
        fx.store
            .move_work_task(&fx.project, id, Column::Doing, ctx(Actor::Ai), t0()),
        Err(CliError::NotConnected)
    ));
    let after = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(after.task_status, Column::Todo);
    assert_eq!(after.history, before.history);
}

#[test]
fn a_board_written_without_a_registry_still_requires_a_connection_to_work() {
    // A restored backup or a hand-written fixture has Doing cards and no `agents.json`. A session
    // without credentials cannot infer its identity from the task's existing owner.
    let fx = fx();
    let id = fx.task(Assignee::Ai);
    fx.store
        .move_work_task_for_user(&fx.project, id, Column::Doing, ctx(Actor::Human), t0())
        .unwrap();
    let registry = std::fs::read_dir(fx.root.path().join("shared/projects"))
        .unwrap()
        .flatten()
        .map(|e| e.path().join("agents.json"))
        .find(|p| p.exists())
        .unwrap();
    std::fs::remove_file(registry).unwrap();

    let _session = enter_session_writes(load_secret);
    let before = fx.store.task(&fx.project, id).unwrap();
    assert!(matches!(
        fx.store.add_result(&fx.project, id, input(), t0()),
        Err(CliError::NotConnected)
    ));
    let after = fx.store.task(&fx.project, id).unwrap();
    assert_eq!(after.task_status, Column::Doing);
    assert_eq!(after.history, before.history);
    assert_eq!(after.results.len(), before.results.len());
}

#[test]
fn listing_agents_repairs_the_default_for_a_legacy_project_before_connection_code_issuance() {
    let fx = fx();
    let id = fx.task(Assignee::Ai);
    fx.store
        .move_work_task_for_user(&fx.project, id, Column::Doing, ctx(Actor::Human), t0())
        .unwrap();
    let registry = fx
        .root
        .path()
        .join("shared/projects")
        .join(fx.project.to_string())
        .join("agents.json");
    std::fs::remove_file(&registry).unwrap();
    let metadata = registry
        .parent()
        .unwrap()
        .join(format!("tasks/{id}/task.json"));
    let mut task_json: serde_json::Value =
        serde_json::from_slice(&task_record::read(&metadata).unwrap()).unwrap();
    task_json["agentId"] = serde_json::Value::Null;
    task_record::write(&metadata, serde_json::to_vec(&task_json).unwrap()).unwrap();

    let agents = fx.store.list_agents(&fx.project).unwrap();
    assert_eq!(agents.len(), 1);
    assert!(agents[0].roles.execution);
    let opened = fx
        .store
        .open_board_connection(&fx.project, &agents[0].id, "codex", "board run", t0())
        .unwrap();
    assert!(!opened.secret.is_empty());
}

#[test]
fn refused_multi_task_question_does_not_touch_connection_or_write_questions() {
    let _session_env = SESSION_ENV_LOCK.lock().unwrap();
    let fx = fx();
    let first = fx.task(Assignee::Ai);
    let second = fx.task(Assignee::Ai);
    let other = fx
        .store
        .register_agent(
            &fx.project,
            "Other",
            board_core::business::store::AgentRoles::NONE,
            None,
            t0(),
        )
        .unwrap();
    for id in [first, second] {
        fx.store
            .move_work_task_for_user(&fx.project, id, Column::Doing, ctx(Actor::Human), t0())
            .unwrap();
    }
    fx.store
        .assign_task_agent(
            &fx.project,
            second,
            Some(&other.id),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    let secret = fx.connect("A-1");
    // SAFETY: only this test sets the session secret; other tests do not mutate it.
    unsafe { std::env::set_var("AGBOARD_CONNECTION_SECRET", &secret) };
    let _session = enter_session_writes(load_secret);
    let connections = fx
        .root
        .path()
        .join("shared/projects")
        .join(fx.project.to_string())
        .join(".internal/connections.json");
    let before_connections = std::fs::read(&connections).unwrap();
    let before_first = fx.store.task(&fx.project, first).unwrap();
    let before_second = fx.store.task(&fx.project, second).unwrap();
    let err = fx
        .store
        .ask_questions(
            &fx.project,
            AskInput {
                actor: Actor::Ai,
                held: false,
                urgent: None,
                kind: board_core::business::decisions::record::QuestionKind::Decision,
                questions: vec![AskQuestion {
                    body: "Which approach?".into(),
                    choices: Vec::new(),
                    recommended_choice_id: None,
                    tasks: Vec::new(),
                    images: Vec::new(),
                }],
                tasks: vec![first, second],
            },
            t0() + chrono::Duration::minutes(2),
        )
        .unwrap_err();
    assert!(
        matches!(err, CliError::NotAssignee { id } if id == second),
        "{err:?}"
    );
    assert_eq!(std::fs::read(&connections).unwrap(), before_connections);
    assert_eq!(fx.store.task(&fx.project, first).unwrap(), before_first);
    assert_eq!(fx.store.task(&fx.project, second).unwrap(), before_second);
    assert!(fx.store.questions(&fx.project).unwrap().is_empty());
    drop(_session);
    // SAFETY: restore the environment after this test's single-threaded session.
    unsafe { std::env::remove_var("AGBOARD_CONNECTION_SECRET") };
}

fn orchestrator<'a>(key: &'a str) -> NewOrchestrator<'a> {
    NewOrchestrator {
        tool: "claude-code",
        session_label: "chat",
        session_key: key,
        working_folder: "work",
        process_pid: 4242,
        process_fingerprint: "4242:1",
    }
}

fn as_secret(secret: Option<&str>) {
    // SAFETY: the callers hold SESSION_ENV_LOCK and run on one thread.
    unsafe {
        match secret {
            Some(secret) => std::env::set_var("AGBOARD_CONNECTION_SECRET", secret),
            None => std::env::remove_var("AGBOARD_CONNECTION_SECRET"),
        }
    }
}

#[test]
fn an_orchestrator_may_write_any_card_and_an_assigned_agent_still_may_not() {
    let _session_env = SESSION_ENV_LOCK.lock().unwrap();
    let fx = fx();
    let id = fx.task(Assignee::Ai);
    // The card ends in Done by an agent below, which needs its condition met.
    fx.store
        .set_acceptance_done(&fx.project, id, "AC-1", true, t0())
        .unwrap();
    let default_agent = fx.store.list_agents(&fx.project).unwrap()[0].id.clone();
    let other = fx
        .store
        .register_agent(
            &fx.project,
            "Screen",
            board_core::business::store::AgentRoles::NONE,
            None,
            t0(),
        )
        .unwrap()
        .id;
    let agent_secret = fx.connect(&other);
    let orch = fx
        .store
        .open_orchestrator_connection(&fx.project, &orchestrator("chat-1"), t0())
        .unwrap();
    let _session = enter_session_writes(load_secret);

    // The card belongs to the default agent: another agent's connection is refused, the
    // orchestrator is not, on every kind of write.
    as_secret(Some(&agent_secret));
    assert!(matches!(
        fx.store
            .move_work_task(&fx.project, id, Column::Doing, ctx(Actor::Ai), t0()),
        Err(CliError::NotAssignee { .. })
    ));
    as_secret(Some(&orch.secret));
    fx.store
        .move_work_task(&fx.project, id, Column::Doing, ctx(Actor::Ai), t0())
        .unwrap();
    assert_eq!(
        fx.store.task(&fx.project, id).unwrap().agent_id.as_deref(),
        Some(default_agent.as_str())
    );
    fx.store.add_result(&fx.project, id, input(), t0()).unwrap();
    fx.store
        .set_agent_status_connected(
            &fx.project,
            id,
            RunState::Running,
            ctx(Actor::Ai),
            &orch.secret,
            t0(),
        )
        .unwrap();
    let running = fx.store.task(&fx.project, id).unwrap();
    // It runs the card without taking it: the owner and the run connection stay.
    assert_eq!(running.agent_id.as_deref(), Some(default_agent.as_str()));
    assert_eq!(running.run_connection_id, None);
    // A change of agent is allowed to it; the assigned agent's connection may not.
    fx.store
        .assign_task_agent(
            &fx.project,
            id,
            Some(&other),
            &board_core::system::runs::state::overlay_tasks,
            t0(),
        )
        .unwrap();
    // The card is now the other agent's: it writes it but cannot hand it back.
    as_secret(Some(&agent_secret));
    fx.store.add_result(&fx.project, id, input(), t0()).unwrap();
    assert!(matches!(
        fx.store.assign_task_agent(
            &fx.project,
            id,
            Some(&default_agent),
            &board_core::system::runs::state::overlay_tasks,
            t0()
        ),
        Err(CliError::NotAssignee { .. })
    ));
    as_secret(Some(&orch.secret));
    fx.store.add_result(&fx.project, id, input(), t0()).unwrap();
    fx.store
        .move_work_task(&fx.project, id, Column::Done, ctx(Actor::Ai), t0())
        .unwrap();
    // A card in Done is writable by it too.
    fx.store.add_result(&fx.project, id, input(), t0()).unwrap();
}

#[test]
fn a_revoked_or_unknown_orchestrator_secret_is_not_connected() {
    let _session_env = SESSION_ENV_LOCK.lock().unwrap();
    let fx = fx();
    let id = fx.task(Assignee::Ai);
    let agent = fx.store.list_agents(&fx.project).unwrap()[0].id.clone();
    let agent_secret = fx.connect(&agent);
    let first = fx
        .store
        .open_orchestrator_connection(&fx.project, &orchestrator("chat-1"), t0())
        .unwrap();
    let other_chat = fx
        .store
        .open_orchestrator_connection(&fx.project, &orchestrator("chat-2"), t0())
        .unwrap();
    // The same session approved again replaces only its own earlier record.
    let second = fx
        .store
        .open_orchestrator_connection(&fx.project, &orchestrator("chat-1"), t0())
        .unwrap();
    let _session = enter_session_writes(load_secret);
    let to_doing = || {
        fx.store
            .move_work_task(&fx.project, id, Column::Doing, ctx(Actor::Ai), t0())
    };
    as_secret(Some(&first.secret));
    assert!(matches!(to_doing(), Err(CliError::NotConnected)));
    as_secret(Some("conn_unknown"));
    assert!(matches!(to_doing(), Err(CliError::NotConnected)));
    // The agent's connection and another session's orchestrator are still live.
    as_secret(Some(&other_chat.secret));
    fx.store.add_result(&fx.project, id, input(), t0()).unwrap();
    as_secret(Some(&second.secret));
    to_doing().unwrap();
    as_secret(Some(&agent_secret));
    fx.store.add_result(&fx.project, id, input(), t0()).unwrap();
}

#[test]
fn a_record_whose_role_and_agent_disagree_is_not_trusted_as_either() {
    let _session_env = SESSION_ENV_LOCK.lock().unwrap();
    let fx = fx();
    let id = fx.task(Assignee::Ai);
    let orch = fx
        .store
        .open_orchestrator_connection(&fx.project, &orchestrator("chat-1"), t0())
        .unwrap();
    // Turn the orchestrator's record into an "agent" record that names no agent.
    let path = walk_connections(fx.root.path());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"role\": \"orchestrator\""));
    std::fs::write(
        &path,
        text.replace("\"role\": \"orchestrator\"", "\"role\": \"agent\""),
    )
    .unwrap();
    let _session = enter_session_writes(load_secret);
    as_secret(Some(&orch.secret));
    assert!(matches!(
        fx.store
            .move_work_task(&fx.project, id, Column::Doing, ctx(Actor::Ai), t0()),
        Err(CliError::NotConnected)
    ));
}

fn walk_connections(dir: &std::path::Path) -> std::path::PathBuf {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            let found = walk_connections(&path);
            if found.exists() {
                return found;
            }
        } else if path.file_name().is_some_and(|n| n == "connections.json") {
            return path;
        }
    }
    dir.join("connections.json.missing")
}

#[path = "support/task_record.rs"]
mod task_record;
