//! Continuing the planning run of a request: resume its session, or start a new one with the
//! earlier runs' log when another agent runs it or the session cannot be resumed; steer it with a
//! note; stop it. It is the same operation as resuming the run of a card, with the request as the
//! owner of the run (see `card_session` for the card).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::domain::ProjectId;
use crate::error::CliError;
use crate::file_store::bindings::resolve_project;
use crate::file_store::qa::MessageView;
use crate::file_store::{FileStore, PlanningAgent};
use crate::rap::scheduler::process::STOP_GRACE;
use crate::rap::scheduler::{Provider, stop_run};
use crate::rap::{NewWork, RapError, RunOwner, SavedSession, WorkId, WorkKind};
use crate::server::AppState;
use crate::server::api::rap::now_secs;
use crate::server::api::rap_bridge::{RunBlock, provider_for_tool, run_blocker};
use crate::server::api::run_brief::plan_brief;

/// Serializes the checks and the start of the runs that continue a plan.
static RESUME_LOCK: Mutex<()> = Mutex::new(());

/// Why a plan was not continued.
#[derive(Debug)]
pub(crate) enum ResumeError {
    /// The plan cannot continue now; the reason is for the person.
    Refused(String),
    Cli(CliError),
    Rap(RapError),
}

impl From<CliError> for ResumeError {
    fn from(error: CliError) -> Self {
        ResumeError::Cli(error)
    }
}

impl From<RapError> for ResumeError {
    fn from(error: RapError) -> Self {
        ResumeError::Rap(error)
    }
}

fn refused<T>(reason: impl Into<String>) -> Result<T, ResumeError> {
    Err(ResumeError::Refused(reason.into()))
}

/// What continuing did.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Continued {
    /// The note was typed into the live session.
    Live,
    /// A run was queued: its work item.
    Run(i64),
}

/// The agent that continues the plan and the provider of its tool: the one a person chose, or
/// the agent of the last run, or the first with the planning role.
fn plan_agent(
    state: &AppState,
    files: &FileStore,
    project: &ProjectId,
    chosen: Option<&str>,
    owner: &RunOwner,
) -> Result<(String, Provider), ResumeError> {
    let last = state
        .rap
        .store
        .latest_run_agent_of(project.as_str(), owner)?;
    let (agent_id, tool) = match chosen.map(str::to_owned).or(last) {
        Some(id) => {
            let Some(agent) = files.registered_agent(project, &id)? else {
                return refused(format!("Agent {id} does not exist."));
            };
            (agent.id, agent.tool)
        }
        None => match files.planning_agent(project) {
            Ok(PlanningAgent::Ready { agent_id, tool }) => (agent_id, Some(tool)),
            Ok(PlanningAgent::NoTool { agent_id }) => (agent_id, None),
            Err(CliError::NoAgentForRole { .. }) => {
                return refused(
                    "No agent has the planning role; give an agent the planning role in settings.",
                );
            }
            Err(error) => return Err(error.into()),
        },
    };
    match provider_for_tool(&state.shared, tool.as_deref()) {
        Some(provider) => Ok((agent_id, provider)),
        None => refused(format!(
            "Agent {agent_id} has no tool set; choose a tool for it in settings."
        )),
    }
}

/// The saved planning session when `agent` can resume it: it ran the session, with the same
/// provider.
fn resumable(
    state: &AppState,
    project: &ProjectId,
    owner: &RunOwner,
    agent: &str,
    provider: Provider,
) -> Result<Option<SavedSession>, RapError> {
    let saved = state
        .rap
        .store
        .board_saved_session_of(project.as_str(), owner)?;
    Ok(saved.filter(|saved| {
        saved.provider == provider.as_str()
            && saved.agent_id.as_deref().is_none_or(|id| id == agent)
    }))
}

/// Stops the live process of the owner's active planning run. The stop is recorded first, so its
/// end is read as a stop; returns whether the run no longer holds a slot.
pub(crate) fn stop_active(state: &AppState, project: &ProjectId, owner: &RunOwner) -> bool {
    let store = &state.rap.store;
    let Ok(session) = store.board_run_session_of(project.as_str(), owner, None) else {
        return false;
    };
    let Some(session) = session else {
        return true;
    };
    let (Some(pid), Some(fingerprint)) = (session.pid, session.fingerprint.clone()) else {
        return false;
    };
    let work = WorkId(session.work_id);
    let _ = store.request_board_run_stop(work, now_secs());
    if !stop_run(&state.rap.live, work.0, pid, &fingerprint, STOP_GRACE) {
        return false;
    }
    state.rap.notify("run_stopped", Some(work), None);
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        match store.board_run_state_of(project.as_str(), owner) {
            Ok(run) if run.state == "running" => std::thread::sleep(Duration::from_millis(100)),
            _ => return true,
        }
    }
    false
}

/// Continues the planning run of `request_id`, with `agent` when a person chose one, and with
/// `note`, a message from the person, when there is one. A run that is going takes the note live
/// when it can, and is otherwise stopped and resumed with it.
pub(crate) fn continue_plan(
    state: &AppState,
    project: &ProjectId,
    request_id: &str,
    agent: Option<&str>,
    note: Option<&str>,
) -> Result<Continued, ResumeError> {
    let files = FileStore::open(&state.shared);
    let MessageView::Request(request) = files.message(project, request_id)? else {
        return refused("Only a request has a plan.");
    };
    let owner = RunOwner::Request(request_id.to_owned());
    let store = &state.rap.store;
    let Some(plan) = store.request_plan_run(project.as_str(), request_id)? else {
        return refused("This request has not started a plan.");
    };
    let _guard = RESUME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let run = store.board_run_state_of(project.as_str(), &owner)?;
    match (run.state, note) {
        ("running", Some(text)) => {
            if let Some(session) = &run.session
                && state.rap.live.is_live(session.work_id)
                && agent.is_none()
            {
                let message = format!(
                    "The person sent a note for the plan of request {request_id}. Follow it as you continue.\n\n{text}"
                );
                state
                    .rap
                    .live
                    .send_user(session.work_id, &message)
                    .map_err(|e| ResumeError::Refused(e.to_string()))?;
                return Ok(Continued::Live);
            }
            if !stop_active(state, project, &owner) {
                return refused("The plan did not leave after it was interrupted; try again.");
            }
        }
        ("running", None) if agent.is_some() => {
            if !stop_active(state, project, &owner) {
                return refused("The plan did not leave after it was interrupted; try again.");
            }
        }
        ("running", None) => return refused("The plan is running."),
        ("queued", _) if agent.is_none() => return refused("The plan is already queued to run."),
        _ => {}
    }
    let (agent_id, provider) = plan_agent(state, &files, project, agent, &owner)?;
    let (name, workspace) = resolve_project(&files, project)?;
    if let Some(RunBlock::Refused(reason)) = run_blocker(
        state,
        &workspace,
        provider,
        (project, &agent_id),
        now_secs(),
    ) {
        return refused(reason);
    }
    // A plan that waits to start gives way to the agent chosen for it.
    if let Ok(waiting) = store.board_run_state_of(project.as_str(), &owner)
        && let (true, Some(work)) = (waiting.state == "queued", waiting.work_id)
    {
        store.cancel_failed_board_run(work)?;
    }
    let saved = resumable(state, project, &owner, &agent_id, provider)?;
    let base = plan_brief(&name, request_id, &request.body, plan.implement);
    let brief = continue_brief(
        state, project, &owner, &workspace, &saved, request_id, &name, note, &base,
    );
    let title = format!("Plan request {request_id}");
    let item = store.create_work(NewWork {
        project_id: project.as_str(),
        workspace: &workspace,
        kind: WorkKind::Task,
        parent_epic_id: None,
        title: &title,
        rank: 0,
    })?;
    store.link_request_rerun(item.id, project.as_str(), request_id, &brief)?;
    files.restart_request_plan(project, request_id)?;
    state
        .rap
        .scheduler
        .configure_agent_work(item.id, provider, true, Some(&agent_id))?;
    if let Some(saved) = &saved {
        store.seed_planning_session(item.id, &saved.provider, &saved.native_id)?;
    }
    state.rap.enqueue_manual_run(item.id);
    state
        .rap
        .notify("planning_started", Some(item.id), Some(item.version));
    Ok(Continued::Run(item.id.0))
}

/// The first instruction of the run that continues a plan: what to check before registering
/// anything, the earlier runs' work when the session is new, the person's note, and the brief of
/// the plan itself.
#[allow(clippy::too_many_arguments)]
fn continue_brief(
    state: &AppState,
    project: &ProjectId,
    owner: &RunOwner,
    workspace: &std::path::Path,
    saved: &Option<SavedSession>,
    request_id: &str,
    name: &str,
    note: Option<&str>,
    base: &str,
) -> String {
    let check = format!(
        "Check what is on the board already (`rap --project \"{name}\" epic ls` and `rap --project \"{name}\" ls`) before you register anything, and never register an epic or a card twice."
    );
    let mut brief = match saved {
        Some(_) => format!(
            "You are resuming the planning of request {request_id} from where you left off. {check}\n\n"
        ),
        None => {
            let log_dir = crate::mode::data_dir_of(&state.shared).join("rap-logs");
            let earlier = crate::server::api::run_log::handoff::handoff(
                &crate::server::api::run_log::handoff::HandoffSource {
                    store: &state.rap.store,
                    log_dir: &log_dir,
                    project: project.as_str(),
                    owner: owner.clone(),
                    workspace,
                    history: &[],
                },
            );
            let mut text = format!(
                "A new session continues the planning of request {request_id}: the earlier session cannot be resumed. {check}\n\n"
            );
            if let Some(earlier) = earlier {
                text.push_str(earlier.trim_end());
                text.push_str("\n\n");
            }
            text
        }
    };
    if let Some(note) = note.map(str::trim).filter(|note| !note.is_empty()) {
        brief.push_str(&format!("## A note from the person\n\n{note}\n\n"));
    }
    brief.push_str(base);
    brief
}
