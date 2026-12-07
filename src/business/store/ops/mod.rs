//! Writes to the shared files.
//!
//! Every write takes the project's write lock, reads the latest files, checks
//! the rules against them, changes only the required items, and saves. The
//! lock covers TASK.md saves made by the CLI and the Web, so a draft check and
//! the body save cannot interleave with another writer. Direct editor saves
//! do not take the lock.

pub(in crate::business) mod assignment;
pub(in crate::business) mod attachment;
pub(in crate::business) mod history_event;
mod onboarding;
mod run_state;
pub(in crate::business) mod save;
pub(in crate::business) mod text;

pub(crate) use assignment::{AgentRecord, registered_agents};
pub use assignment::{
    AgentRef, AgentRole, AgentRoles, AgentScope, AgentView, AgentsFile, ApprovedRequest, ApprovedVia,
    Connected,
    ConnectionRole, ConnectionView, EpicAssignReport, EpicAssignRow, EpicAssignState,
    IDLE_RUN_MINUTES, NewOrchestrator, ORCHESTRATOR_IDLE_HOURS, OrchestratorConnected,
    OrchestratorView, PlanningAgent, PutRunState, RunCards, RunScope, RunsBoardWork,
    STALE_RUN_SECONDS, SessionWrites, Verified, enter_session_writes,
};
pub use run_state::{Reporter, RunReport};

pub(in crate::business) use self::history_event::{
    HistoryKind, Transition, reason_or_default, transition_event,
};
pub(in crate::business) use self::save::{
    save_task, save_task_planning, save_task_text, save_task_with_markdown,
};
pub(in crate::business) use self::text::{write_parts, write_text};

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};

use super::io;
use super::layout;
use super::lock::WriteLock;
use super::model::ProjectFile;
use super::reader;
use super::transaction;
use crate::clock::{format_utc, parse_utc};
use crate::domain::{Column, ProjectId};
use crate::error::CliError;

/// A timestamp as it is stored: UTC, second precision.
pub(in crate::business) fn stamp(now: DateTime<Utc>) -> DateTime<Utc> {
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
    Ok((dir, lock))
}

pub(in crate::business) fn save_project(
    shared: &Path,
    project_dir: &Path,
    file: &ProjectFile,
) -> Result<(), CliError> {
    let path = layout::project_file(project_dir);
    io::write_json(&path, file, &layout::shared_label(shared, &path))
}

/// The position after the last unarchived task of a lane, read from the files.
/// Tasks whose `task.json` is broken are not counted.
pub(in crate::business) fn lane_end(
    shared: &Path,
    project: &ProjectId,
    lane: Column,
) -> Result<i64, CliError> {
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
