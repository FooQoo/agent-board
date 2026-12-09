//! Agents and their connections.
//!
//! An agent is a registered worker with planning and execution roles (`agents.json`); a connection is the parent session that runs
//! it right now (`.internal/connections.json`). A person registers agents in the web UI; the
//! board opens a connection for each session it starts and gives the session its secret in its
//! environment. Every write that depends on a connection checks the secret under the project lock before it
//! changes anything. The secret's digest is stored; the secret itself never is.

mod assign;
mod board_connect;
mod board_running;
mod connect;
mod documents;
mod epic_assign;
mod epic_start;
mod guard;
mod idle;
mod model;
mod orchestrator;
mod orchestrator_approve;
mod orchestrator_end;
mod planning_agent;
mod registry;
mod report_approve;
mod revoke;
mod roles;
mod run_cards;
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
use super::{
    HistoryKind, Transition, lock_project, save_task, save_task_with_markdown, stamp,
    transition_event,
};
use crate::domain::{Assignee, Column, ProjectId, RunState};
use crate::error::CliError;

pub use board_running::PutRunState;
use board_running::running_on_board;
pub(in crate::business) use connect::fresh_connection_locked;
use documents::*;
pub use epic_assign::{AgentRef, EpicAssignReport, EpicAssignRow, EpicAssignState};
pub use guard::{SessionWrites, enter_session_writes};
pub(in crate::business) use guard::{
    check_session_write, check_session_write_without_touch, ensure_session_may_write, exempt,
    new_task_agent_id_locked, session_request_locked,
};
pub use model::*;
use model::{ConnectionRecord, ConnectionsFile};
pub use orchestrator::NewOrchestrator;
pub use orchestrator_approve::{
    ApprovedVia, ORCHESTRATOR_IDLE_HOURS, OrchestratorView, RunsBoardWork,
};
pub use planning_agent::PlanningAgent;
pub(crate) use registry::registered_agents;
pub(in crate::business) use registry::{ensure_agent_live_locked, resolve_agent_id_locked};
pub use report_approve::ApprovedRequest;
use revoke::{kept, revoke_where};
pub use roles::AgentRole;
pub use run_cards::RunCards;
pub(crate) use store::digest_of;
use store::*;
pub(in crate::business) use store::{authorize_locked, authorize_locked_without_touch};
