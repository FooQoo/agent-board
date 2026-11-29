//! Agents and their connections.
//!
//! An agent is a registered role (`agents.json`); a connection is the parent session that runs
//! it right now (`.internal/connections.json`). A person registers agents and issues one-time
//! connection codes in the web UI; a session exchanges a code for a secret with `agpj connect`.
//! Every write that depends on a connection checks the secret under the project lock before it
//! changes anything. The secret's digest is stored; the secret itself never is.

mod assign;
mod board_connect;
mod connect;
mod default_tool;
mod epic_assign;
mod guard;
mod idle;
mod model;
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
use crate::error::AgpjError;

use board_connect::NewConnection;
pub(in crate::file_store::ops) use connect::fresh_connection_locked;
pub use epic_assign::{AgentRef, EpicAssignReport, EpicAssignRow, EpicAssignState};
pub use guard::{SessionWrites, enter_session_writes};
pub(in crate::file_store::ops) use guard::{
    check_session_write, check_session_write_without_touch, default_agent_id_locked,
    ensure_session_may_write, exempt,
};
pub use model::*;
use model::{ConnectCode, ConnectionRecord, ConnectionsFile};
pub(in crate::file_store::ops) use registry::{ensure_agent_live_locked, resolve_agent_id_locked};
pub(crate) use registry::{registered_agents, registered_default_agent_id};
pub(crate) use store::digest_of;
use store::*;
pub(in crate::file_store::ops) use store::{authorize_locked, authorize_locked_without_touch};
