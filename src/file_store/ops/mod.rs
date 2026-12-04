//! Writes to the shared files.
//!
//! Every write takes the project's write lock, reads the latest files, checks
//! the rules against them, changes only the required items, and saves. The
//! lock covers TASK.md saves made by the CLI and the Web, so a draft check and
//! the body save cannot interleave with another writer. Direct editor saves
//! do not take the lock.

mod acceptance_check;
mod agent;
mod assignment;

mod attachment;
mod completion;
mod epic;
mod history_event;
mod onboarding;
mod qa;
mod ready;
mod release_doc;
mod release_notes;
mod request_create;
mod run_state;
mod save;
mod send;
mod send_group;
mod task;
mod text;
mod version;
mod version_names;
mod version_plan;

pub(crate) use assignment::{AgentRecord, registered_agents, registered_execution_agent_id};
pub use assignment::{
    AgentRef, AgentRole, AgentRoles, AgentScope, AgentView, AgentsFile, ApprovedVia, Connected,
    ConnectionRole, ConnectionView, EpicAssignReport, EpicAssignRow, EpicAssignState,
    IDLE_RUN_MINUTES, NewOrchestrator, ORCHESTRATOR_IDLE_HOURS, OrchestratorConnected,
    OrchestratorView, PlanningAgent, RunCards, RunScope, STALE_RUN_SECONDS, SessionWrites,
    Verified, enter_session_writes,
};
pub(in crate::file_store) use qa::migrate_legacy_locked;
use qa::task_waits;
pub use qa::{
    Accepted, AnswerItem, AskInput, AskQuestion, FiledApproval, RequestImage, SendRequestInput,
};
pub use release_doc::ReleaseDoc;
pub use send::EpicSent;
pub use send_group::GroupSent;
pub use task::{ImageChanges, MAX_RESULTS, RecordedResult, ResultInput};
pub use version::{EpicVersionSet, ProjectVersions, VersionChoice};
pub use version_plan::{EpicVersionPlan, EpicVersionScope, SkipReason};

use self::history_event::{HistoryKind, Transition, reason_or_default, transition_event};
use self::save::{save_task, save_task_planning, save_task_text, save_task_with_markdown};
use self::text::{write_parts, write_text};

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};

use super::io;
use super::layout;
use super::lock::WriteLock;
use super::model::{ProjectFile, TaskFile};
use super::reader;
use super::transaction;
use crate::clock::{format_utc, parse_utc};
use crate::domain::{Actor, Column, ProjectId};
use crate::error::CliError;

/// A Done task is immutable to agent-facing FileStore operations. User
/// operations keep their existing reopen/edit paths.
pub(super) fn ensure_ai_task_not_done(task: &TaskFile, actor: Actor) -> Result<(), CliError> {
    if actor == Actor::Ai && task.task_status == Column::Done {
        Err(CliError::TaskIsDone { id: task.id })
    } else {
        Ok(())
    }
}

/// A timestamp as it is stored: UTC, second precision.
pub(super) fn stamp(now: DateTime<Utc>) -> DateTime<Utc> {
    parse_utc(&format_utc(now)).unwrap_or(now)
}

/// Check that the project exists and take its write lock. The returned folder
/// is the project folder.
pub(crate) fn lock_project(
    shared: &Path,
    project: &ProjectId,
) -> Result<(PathBuf, WriteLock), CliError> {
    let dir = reader::project_dir_checked(shared, project)?;
    let lock = WriteLock::acquire(&layout::write_lock(&dir))?;
    transaction::recover_locked(&dir)?;
    migrate_legacy_locked(shared, project, &dir)?;
    Ok((dir, lock))
}

pub(super) fn save_project(
    shared: &Path,
    project_dir: &Path,
    file: &ProjectFile,
) -> Result<(), CliError> {
    let path = layout::project_file(project_dir);
    io::write_json(&path, file, &layout::shared_label(shared, &path))
}

/// The position after the last unarchived task of a lane, read from the files.
/// Tasks whose `task.json` is broken are not counted.
pub(super) fn lane_end(shared: &Path, project: &ProjectId, lane: Column) -> Result<i64, CliError> {
    let project_dir = layout::project_dir(shared, project);
    let mut last = 0;
    for task_id in reader::task_ids(&project_dir)? {
        if let Ok(load) = reader::read_task_lenient(shared, project, task_id) {
            let task = load.view;
            if task.task_status == lane && task.archived_at.is_none() {
                last = last.max(task.position);
            }
        }
    }
    last.checked_add(1)
        .ok_or_else(|| io::write_error("task.json", "The lane position overflowed."))
}
