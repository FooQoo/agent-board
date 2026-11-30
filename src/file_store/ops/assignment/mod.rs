//! Agents and their connections.
//!
//! An agent is a registered worker with planning and execution roles (`agents.json`); a connection is the parent session that runs
//! it right now (`.internal/connections.json`). A person registers agents in the web UI; the
//! board opens a connection for each session it starts and gives the session its secret in its
//! environment. Every write that depends on a connection checks the secret under the project lock before it
//! changes anything. The secret's digest is stored; the secret itself never is.

mod assign;
mod board_connect;
mod connect;
mod default_tool;
mod defaults;
mod epic_assign;
mod guard;
mod idle;
mod model;
mod orchestrator;
mod orchestrator_approve;
mod orchestrator_end;
mod registry;
mod stop;
mod store;

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::super::FileStore;
use super::super::io;
use super::super::layout;
use super::super::model::TaskFile;
use super::super::reader;
use super::{HistoryKind, Transition, lock_project, save_task, stamp, transition_event};
use crate::domain::{Assignee, Column, ProjectId, RunState};
use crate::error::CliError;

pub(in crate::file_store::ops) use connect::fresh_connection_locked;
pub use default_tool::PlanningAgent;
use defaults::{ensure_defaults_keep_roles, fill_defaults};
pub use epic_assign::{AgentRef, EpicAssignReport, EpicAssignRow, EpicAssignState};
pub use guard::{SessionWrites, enter_session_writes};
pub(in crate::file_store::ops) use guard::{
    check_session_write, check_session_write_without_touch, default_agent_id_locked,
    ensure_session_may_write, exempt,
};
pub use model::*;
use model::{ConnectionRecord, ConnectionsFile};
pub use orchestrator::NewOrchestrator;
pub use orchestrator_approve::{ApprovedVia, ORCHESTRATOR_IDLE_HOURS, OrchestratorView};
pub(in crate::file_store::ops) use registry::{ensure_agent_live_locked, resolve_agent_id_locked};
pub(crate) use registry::{registered_agents, registered_default_agent_id};
pub(crate) use store::digest_of;
use store::*;
pub(in crate::file_store::ops) use store::{authorize_locked, authorize_locked_without_touch};
