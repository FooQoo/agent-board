//! The write guard: who may change a task from Doing onward.
//!
//! A command-line process marks itself as a session once ([`enter_session_writes`]); the web server
//! never does, because a person acts there. While marked, every task save checks, under the project
//! lock and against the files as they are, that the connection of the calling session belongs to
//! the agent the task is assigned to, or is an orchestrator the user approved, which may write any task. A Todo plan stays co-editable. Nothing is trusted from the
//! caller: not the task number, an agent name, a session ID, or the claimed actor.

use std::cell::Cell;
use std::path::Path;

use super::*;
use crate::business::store::model::TaskMetadata;

/// How a session finds the secret it writes with.
type SecretLoader = fn() -> Option<String>;

thread_local! {
    static SESSION: Cell<Option<SecretLoader>> = const { Cell::new(None) };
    static EXEMPT: Cell<u32> = const { Cell::new(0) };
}

/// Marks this thread as a session's command line until dropped.
pub struct SessionWrites(());

/// Check every task write of this thread against the session's connection. `load_secret` finds
/// the secret the session writes with; it is asked at each checked write, so a secret kept after
/// the command started still counts.
pub fn enter_session_writes(load_secret: SecretLoader) -> SessionWrites {
    SESSION.with(|s| s.set(Some(load_secret)));
    SessionWrites(())
}

/// The secret the session writes with, when this thread is a session's command line.
fn session_secret() -> Option<String> {
    SESSION.with(Cell::get).and_then(|load| load())
}

impl Drop for SessionWrites {
    fn drop(&mut self) {
        SESSION.with(|s| s.set(None));
    }
}

/// Planning and bookkeeping writes that belong to the project, not to the agent that works a
/// card (version plans, release notes, epic membership, pausing runs): not checked while held.
pub(in crate::business::store::ops) struct Exempt(());

pub(in crate::business::store::ops) fn exempt() -> Exempt {
    EXEMPT.with(|e| e.set(e.get() + 1));
    Exempt(())
}

impl Drop for Exempt {
    fn drop(&mut self) {
        EXEMPT.with(|e| e.set(e.get().saturating_sub(1)));
    }
}

fn guarded(assignee: Assignee, status: Column) -> bool {
    assignee == Assignee::Ai && matches!(status, Column::Doing | Column::Done)
}

/// Check a save of `task` against what is on disk (`old`). Refuses before anything is written.
pub(in crate::business::store::ops) fn check_session_write(
    shared: &Path,
    dir: &Path,
    old: Option<&TaskMetadata>,
    task: &TaskFile,
) -> Result<(), CliError> {
    check_session_write_inner(shared, dir, old, task, true)
}

/// Check a task write without refreshing connection activity. Multi-task operations use this
/// for their full authorization preflight, then perform the ordinary check once all targets pass.
pub(in crate::business::store::ops) fn check_session_write_without_touch(
    shared: &Path,
    dir: &Path,
    old: Option<&TaskMetadata>,
    task: &TaskFile,
) -> Result<(), CliError> {
    check_session_write_inner(shared, dir, old, task, false)
}

fn check_session_write_inner(
    shared: &Path,
    dir: &Path,
    old: Option<&TaskMetadata>,
    task: &TaskFile,
    touch: bool,
) -> Result<(), CliError> {
    if SESSION.with(Cell::get).is_none() {
        return Ok(());
    }
    if EXEMPT.with(Cell::get) > 0 {
        return Ok(());
    }
    let old_guarded = old.is_some_and(|o| guarded(o.assignee, o.task_status));
    if !old_guarded && !guarded(task.assignee, task.task_status) {
        return Ok(());
    }
    let old_agent = match old {
        Some(o) => o.agent_id.as_deref(),
        None => task.agent_id.as_deref(),
    };
    let owner = resolve_agent_id_locked(shared, dir, old_agent)?;
    let secret = session_secret().ok_or(CliError::NotConnected)?;
    let authorize = |verified: &Verified| {
        // An approved orchestrator writes any card, and may hand one to another agent.
        if verified.role == ConnectionRole::Orchestrator {
            crate::business::store::writer::mark_current_thread();
            return Ok(());
        }
        let Some(agent) = verified.agent_id.as_deref() else {
            return Err(CliError::NotConnected);
        };
        // A session never hands a card to another agent; only a person does.
        let kept = task.agent_id.as_deref() == old_agent
            || (old_agent.is_none() && task.agent_id.as_deref() == Some(agent));
        if owner.as_deref() != Some(agent) || !kept {
            return Err(CliError::NotAssignee { id: task.id });
        }
        Ok(())
    };
    if touch {
        authorize_locked(shared, dir, &secret, stamp(chrono::Utc::now()), authorize)?;
    } else {
        super::authorize_locked_without_touch(shared, dir, &secret, authorize)?;
    }
    Ok(())
}

/// The request whose planning run the calling session belongs to, read from the session's
/// connection under the project lock. `None` for the web server, for a session outside the
/// board's runs, for the run of a card, and when the secret is missing or no longer valid: the
/// write it goes with is then simply not linked to a request.
pub(in crate::business::store::ops) fn session_request_locked(
    shared: &Path,
    dir: &Path,
) -> Option<String> {
    let secret = session_secret()?;
    let verified = super::authorize_locked_without_touch(shared, dir, &secret, |_| Ok(())).ok()?;
    match verified.run {
        Some(RunScope::Request { request_id }) if !request_id.is_empty() => Some(request_id),
        _ => None,
    }
}

/// [`check_session_write`] for an operation that writes side files before it saves the task:
/// run it first, so a refused write leaves nothing behind.
pub(in crate::business::store::ops) fn ensure_session_may_write(
    shared: &Path,
    dir: &Path,
    task: &TaskFile,
) -> Result<(), CliError> {
    check_session_write(shared, dir, None, task)
}

/// The agent a new AI task is given: the first live agent with the execution role. A project with
/// no live agent at all gets its first agent, with both roles, so the first AI task creates the
/// first agent. When agents exist but none has the execution role, the task gets no agent and
/// the agent is chosen when it runs.
pub(in crate::business::store::ops) fn new_task_agent_id_locked(
    shared: &Path,
    dir: &Path,
    language: crate::business::store::history_language::HistoryLanguage,
    now: DateTime<Utc>,
) -> Result<Option<String>, CliError> {
    let file: AgentsFile = load(shared, &agents_path(dir))?;
    if let Some(agent) = file.agent_of_card(None) {
        return Ok(Some(agent));
    }
    if file.agents.iter().any(|agent| agent.archived_at.is_none()) {
        return Ok(None);
    }
    create_first_agent_locked(shared, dir, file, language, now).map(Some)
}

/// Create an agent with both roles, named after the language, and save the registry.
pub(in crate::business::store::ops) fn create_first_agent_locked(
    shared: &Path,
    dir: &Path,
    mut file: AgentsFile,
    language: crate::business::store::history_language::HistoryLanguage,
    now: DateTime<Utc>,
) -> Result<String, CliError> {
    let base = match language {
        crate::business::store::history_language::HistoryLanguage::Japanese => "エージェント",
        crate::business::store::history_language::HistoryLanguage::English => "Agent",
    };
    let mut name = base.to_string();
    let mut n = 1;
    while ensure_name_free(&file, &name, None).is_err() {
        n += 1;
        name = format!("{base} {n}");
    }
    let id = format!("A-{}", file.next_agent_id);
    file.next_agent_id += 1;
    file.agents.push(AgentRecord {
        id: id.clone(),
        name,
        roles: AgentRoles::BOTH,
        max_sessions: default_session_limit(),
        tool: None,
        created_at: stamp(now),
        archived_at: None,
    });
    save_agents(shared, dir, &file)?;
    Ok(id)
}
