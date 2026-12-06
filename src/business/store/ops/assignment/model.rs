//! The stored records and the views of agents and connections.

use std::num::NonZeroU32;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::RunCards;

/// The `formatVersion` of `agents.json` and `.internal/connections.json`.
pub const REGISTRY_FORMAT_VERSION: u32 = 1;
/// The longest agent name, in characters.
pub const MAX_AGENT_NAME_CHARS: usize = 50;
/// A running task whose connection shows no activity for this long counts as waiting. A session
/// that is killed or crashes sends no end notice, so this is how its task returns to waiting.
pub const STALE_RUN_SECONDS: i64 = 30 * 60;
/// A running AI task in Doing whose history has not been updated for this long is put back to
/// waiting, whatever its connection shows. The nudge (`STALE_RUNNING_MINUTES`) comes first.
pub const IDLE_RUN_MINUTES: i64 = 60;
/// A connection's `lastActivityAt` is rewritten at most this often.
pub(super) const TOUCH_INTERVAL_SECONDS: i64 = 30;
pub(super) const SECRET_PREFIX: &str = "conn_";

/// The roles an agent can take. Both false means the agent has no role: it is never picked on its
/// own and works only where it is chosen by name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct AgentRoles {
    /// The agent can plan requests.
    pub planning: bool,
    /// The agent can run cards.
    pub execution: bool,
}

impl AgentRoles {
    /// No role.
    pub const NONE: Self = Self {
        planning: false,
        execution: false,
    };
    /// Both roles.
    pub const BOTH: Self = Self {
        planning: true,
        execution: true,
    };
}

pub(super) const fn default_session_limit() -> NonZeroU32 {
    NonZeroU32::new(3).unwrap()
}

/// One registered agent. The ID never changes, so cards keep pointing at it through renames.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct AgentRecord {
    pub id: String,
    pub name: String,
    pub roles: AgentRoles,
    #[serde(default = "default_session_limit")]
    pub max_sessions: NonZeroU32,
    /// The AI tool: `codex`, `claude-code`, or `external:<id>` of a provider; unset means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(with = "crate::clock::serde_utc")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "crate::clock::serde_opt_utc")]
    pub archived_at: Option<DateTime<Utc>>,
}

/// `agents.json`: the project's registered agents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct AgentsFile {
    pub format_version: u32,
    /// The number the next agent gets; numbers are never reused.
    pub next_agent_id: u32,
    pub agents: Vec<AgentRecord>,
}

impl Default for AgentsFile {
    fn default() -> Self {
        Self {
            format_version: REGISTRY_FORMAT_VERSION,
            next_agent_id: 1,
            agents: Vec::new(),
        }
    }
}

/// What a connection may do. An agent connection works the cards of its own agent; an
/// orchestrator is a session the user approved for their own chat and may write any card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionRole {
    Agent,
    Orchestrator,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ConnectionRecord {
    pub(super) id: String,
    pub(super) role: ConnectionRole,
    /// The agent the connection works as; `null` for an orchestrator.
    pub(super) agent_id: Option<String>,
    pub(super) secret_digest: String,
    pub(super) tool: String,
    pub(super) session_label: String,
    /// Orchestrator only: the key of the chat session that was approved.
    pub(super) session_key: Option<String>,
    /// Orchestrator only: the folder the approved session works in.
    pub(super) working_folder: Option<String>,
    /// Orchestrator only: the process id of the approved session.
    pub(super) process_pid: Option<u32>,
    /// Orchestrator only: the process id plus start time, to tell a reused id apart.
    pub(super) process_fingerprint: Option<String>,
    /// Orchestrator only: when the user approved the connection.
    #[serde(with = "crate::clock::serde_opt_utc")]
    pub(super) approved_at: Option<DateTime<Utc>>,
    /// Orchestrator only: where the person approved it, `phone` or `local`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) approved_via: Option<String>,
    #[serde(with = "crate::clock::serde_utc")]
    pub(super) issued_at: DateTime<Utc>,
    #[serde(with = "crate::clock::serde_utc")]
    pub(super) last_activity_at: DateTime<Utc>,
    #[serde(with = "crate::clock::serde_opt_utc")]
    pub(super) revoked_at: Option<DateTime<Utc>>,
    pub(super) replaced_by: Option<String>,
    /// Agent only: the board run the connection was opened for. Absent for a session
    /// connection, which is the agent's one connection outside the board's runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) run: Option<RunScope>,
    /// Board run only: the attempt (`attempts.id` in `agboard.db`) the board opened the
    /// connection for. The board releases the connection by this id when the attempt ends, so
    /// the release needs no memory of the server that opened it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) attempt_id: Option<i64>,
}

/// The board run an agent connection belongs to. Each run of a card has its own connection, so
/// cards of one agent can run side by side; only a new run of the same card replaces it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase", tag = "kind")]
pub enum RunScope {
    /// The run of a card.
    #[serde(rename_all = "camelCase")]
    Card { task_id: i64 },
    /// The run of an epic: one session for the whole epic, working on its cards one after
    /// another.
    #[serde(rename_all = "camelCase")]
    Epic { epic_id: String },
    /// The planning run of a request without a card. The questions its session asks are
    /// recorded on that request.
    #[serde(rename_all = "camelCase")]
    Request {
        #[serde(default)]
        request_id: String,
    },
}

/// `.internal/connections.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ConnectionsFile {
    pub(super) format_version: u32,
    pub(super) connections: Vec<ConnectionRecord>,
}

impl Default for ConnectionsFile {
    fn default() -> Self {
        Self {
            format_version: REGISTRY_FORMAT_VERSION,
            connections: Vec::new(),
        }
    }
}

/// What callers see of a connection: never the digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionView {
    pub id: String,
    pub role: ConnectionRole,
    pub agent_id: Option<String>,
    pub tool: String,
    pub session_label: String,
    #[serde(with = "crate::clock::serde_utc")]
    pub issued_at: DateTime<Utc>,
    #[serde(with = "crate::clock::serde_utc")]
    pub last_activity_at: DateTime<Utc>,
}

impl From<&ConnectionRecord> for ConnectionView {
    fn from(record: &ConnectionRecord) -> Self {
        Self {
            id: record.id.clone(),
            role: record.role,
            agent_id: record.agent_id.clone(),
            tool: record.tool.clone(),
            session_label: record.session_label.clone(),
            issued_at: record.issued_at,
            last_activity_at: record.last_activity_at,
        }
    }
}

/// An agent with its active connection, if any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentView {
    pub id: String,
    pub name: String,
    pub roles: AgentRoles,
    pub max_sessions: NonZeroU32,
    pub tool: Option<String>,
    #[serde(with = "crate::clock::serde_utc")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "crate::clock::serde_opt_utc")]
    pub archived_at: Option<DateTime<Utc>>,
    pub connection: Option<ConnectionView>,
}

/// A connection the board opened: the secret is returned once and not stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connected {
    pub agent: AgentView,
    pub connection: ConnectionView,
    /// The secret of the new connection. The session keeps it; the board keeps only its digest.
    pub secret: String,
}

/// The connection a verified secret belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    pub role: ConnectionRole,
    /// The agent an agent connection works as; `None` for an orchestrator.
    pub agent_id: Option<String>,
    pub connection_id: String,
    /// The board run the connection was opened for; `None` outside the board's runs.
    pub run: Option<RunScope>,
}

/// An orchestrator connection the user approved: the secret is returned once and not stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestratorConnected {
    pub connection: ConnectionView,
    pub secret: String,
}

/// The agent a connected session works as, and the first live agent with the execution role. A
/// task file that names no agent belongs to that agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentScope {
    pub agent: String,
    pub execution_agent: Option<String>,
    /// The cards of the board run the session was started for; `None` when it was not started
    /// for cards (a session a person opened, a planning run).
    pub cards: Option<RunCards>,
}

impl AgentScope {
    /// Whether a task with this stored agent belongs to the session's agent.
    pub fn owns(&self, stored: Option<&str>) -> bool {
        match stored {
            Some(id) => id == self.agent,
            None => self.execution_agent.as_deref() == Some(self.agent.as_str()),
        }
    }
}
