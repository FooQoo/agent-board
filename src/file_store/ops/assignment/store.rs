//! Reading and saving the two files, and the checks every operation shares.

use super::*;

pub(crate) fn digest_of(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(super) fn random_bytes<const N: usize>() -> Result<[u8; N], CliError> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|e| CliError::DatabaseError {
        reason: format!("No random bytes: {e}."),
    })?;
    Ok(bytes)
}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(super) fn agents_path(project_dir: &std::path::Path) -> std::path::PathBuf {
    project_dir.join("agents.json")
}

pub(super) fn connections_path(project_dir: &std::path::Path) -> std::path::PathBuf {
    project_dir.join(".internal").join("connections.json")
}

pub(super) fn load<T: serde::de::DeserializeOwned + Default>(
    shared: &std::path::Path,
    path: &std::path::Path,
) -> Result<T, CliError> {
    let label = layout::shared_label(shared, path);
    // Only a confirmed missing file is an empty registry; an unreadable parent is an error.
    if !path.try_exists().map_err(|e| io::read_error(&label, e))? {
        return Ok(T::default());
    }
    let text = io::read_text(path, &label)?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| CliError::FileInvalid {
            file: label.clone(),
            field: String::new(),
            reason: format!("The JSON is malformed: {e}."),
        })?;
    crate::file_store::validate::check_format_version(&value, &label)?;
    serde_json::from_value(value).map_err(|e| {
        let message = e.to_string();
        CliError::FileInvalid {
            file: label,
            field: message.split('`').nth(1).unwrap_or("").to_string(),
            reason: message,
        }
    })
}

/// Save `agents.json`. Nothing else writes the file.
pub(super) fn save_agents(
    shared: &std::path::Path,
    project_dir: &std::path::Path,
    agents: &AgentsFile,
) -> Result<(), CliError> {
    let path = agents_path(project_dir);
    io::write_json(&path, agents, &layout::shared_label(shared, &path))
}

/// Save `.internal/connections.json`. Nothing else writes the file, apart from
/// [`connections_change`] for a change that must commit with a message. Both save only the
/// active connections (see [`kept`]).
pub(super) fn save_connections(
    shared: &std::path::Path,
    project_dir: &std::path::Path,
    connections: &ConnectionsFile,
) -> Result<(), CliError> {
    let path = connections_path(project_dir);
    io::write_json(
        &path,
        &kept(connections),
        &layout::shared_label(shared, &path),
    )
}

/// The records worth saving: the active ones. A revoked record authorizes nothing and nothing
/// reads it (a secret without a record is refused the same way, and a card whose connection is
/// gone is paused the same way), so it is dropped when the file is next saved instead of
/// piling up with every run.
fn kept(connections: &ConnectionsFile) -> ConnectionsFile {
    ConnectionsFile {
        format_version: connections.format_version,
        connections: connections
            .connections
            .iter()
            .filter(|c| is_active(c))
            .cloned()
            .collect(),
    }
}

/// `connections` as one change of a batch, so it commits together with the other files of the
/// batch or not at all.
pub(super) fn connections_change(
    shared: &std::path::Path,
    project_dir: &std::path::Path,
    connections: &ConnectionsFile,
) -> Result<crate::file_store::ops::save::FileChange, CliError> {
    let path = connections_path(project_dir);
    let label = layout::shared_label(shared, &path);
    let old = match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(io::read_error(&label, e)),
    };
    let mut new =
        serde_json::to_vec_pretty(&kept(connections)).map_err(|e| io::write_error(&label, e))?;
    new.push(b'\n');
    Ok(crate::file_store::ops::save::FileChange {
        target: std::path::PathBuf::from(".internal/connections.json"),
        old,
        new: Some(new),
    })
}

pub(super) fn check_text(field: &str, text: &str, max: usize) -> Result<String, CliError> {
    let trimmed = text.trim();
    if trimmed.is_empty() && field == "name" {
        return Err(CliError::InvalidValue {
            field: field.into(),
            reason: "The name cannot be empty.".into(),
        });
    }
    if trimmed.chars().count() > max {
        return Err(CliError::InvalidValue {
            field: field.into(),
            reason: format!("The {field} can have at most {max} characters."),
        });
    }
    if trimmed.chars().any(char::is_control) {
        return Err(CliError::InvalidValue {
            field: field.into(),
            reason: format!("The {field} must be one line of plain text."),
        });
    }
    Ok(trimmed.to_string())
}

/// The wire spellings of the tools an agent can run with: the two built in, and
/// `external:<id>` for a provider registered in `providers.json` next to the shared folder.
pub(super) fn check_tool(shared: &std::path::Path, tool: &str) -> Result<String, CliError> {
    if matches!(tool, "codex" | "claude-code") {
        return Ok(tool.to_string());
    }
    let registered = tool
        .strip_prefix(crate::providers::TOOL_PREFIX)
        .is_some_and(|id| {
            crate::providers::load_from(&crate::providers::path_near(shared))
                .providers
                .iter()
                .any(|p| p.id == id)
        });
    if registered {
        return Ok(tool.to_string());
    }
    Err(CliError::InvalidValue {
        field: "tool".into(),
        reason: "The tool must be codex, claude-code, or a provider registered in providers.json (external:<id>).".into(),
    })
}

pub(super) fn is_active(record: &ConnectionRecord) -> bool {
    record.revoked_at.is_none()
}

/// The one way a connection ends: every active record `which` picks is revoked at `now`, and
/// marked as replaced by `replaced_by` when a new connection takes its place. Returns the IDs
/// of the agent connections it revoked, the only ones a card can run on; the caller puts those
/// cards back to waiting (see `FileStore::revoke_locked`). An orchestrator holds no run, so
/// revoking one needs nothing more.
pub(super) fn revoke_where(
    connections: &mut ConnectionsFile,
    now: DateTime<Utc>,
    replaced_by: Option<&str>,
    which: impl Fn(&ConnectionRecord) -> bool,
) -> Vec<String> {
    let mut agents = Vec::new();
    for record in connections
        .connections
        .iter_mut()
        .filter(|c| is_active(c) && which(c))
    {
        record.revoked_at = Some(now);
        record.replaced_by = replaced_by.map(str::to_string);
        if record.role == ConnectionRole::Agent {
            agents.push(record.id.clone());
        }
    }
    agents
}

/// Whether the record is an active connection of this agent. An orchestrator never is.
pub(super) fn is_agent_connection(record: &ConnectionRecord, agent_id: &str) -> bool {
    record.role == ConnectionRole::Agent
        && record.agent_id.as_deref() == Some(agent_id)
        && is_active(record)
}

/// The connection that stands for the agent when one is shown or asked for: its newest active
/// one. An agent can hold several at once, one per board run besides its session connection.
pub(super) fn agent_connection<'a>(
    connections: &'a ConnectionsFile,
    agent_id: &str,
) -> Option<&'a ConnectionRecord> {
    connections
        .connections
        .iter()
        .rfind(|c| is_agent_connection(c, agent_id))
}

pub(super) fn view_of(agent: &AgentRecord, connections: &ConnectionsFile) -> AgentView {
    AgentView {
        id: agent.id.clone(),
        name: agent.name.clone(),
        roles: agent.roles,
        max_sessions: agent.max_sessions,
        tool: agent.tool.clone(),
        created_at: agent.created_at,
        archived_at: agent.archived_at,
        connection: agent_connection(connections, &agent.id).map(ConnectionView::from),
    }
}

pub(super) fn find_agent<'a>(file: &'a AgentsFile, id: &str) -> Result<&'a AgentRecord, CliError> {
    file.agents
        .iter()
        .find(|agent| agent.id == id)
        .ok_or_else(|| CliError::AgentNotFound { agent: id.into() })
}

pub(super) fn ensure_name_free(
    file: &AgentsFile,
    name: &str,
    except: Option<&str>,
) -> Result<(), CliError> {
    let taken = file
        .agents
        .iter()
        .any(|a| a.archived_at.is_none() && a.name == name && Some(a.id.as_str()) != except);
    if taken {
        Err(CliError::AgentNameTaken { name: name.into() })
    } else {
        Ok(())
    }
}

/// Look the secret up under the project lock, and record the activity when it is a while old.
pub(in crate::file_store::ops) fn verify_locked(
    shared: &std::path::Path,
    dir: &std::path::Path,
    secret: &str,
    now: DateTime<Utc>,
) -> Result<Verified, CliError> {
    authorize_locked(shared, dir, secret, now, |_| Ok(()))
}

/// Record activity only after the caller authorizes its operation under the same lock.
pub(in crate::file_store::ops) fn authorize_locked(
    shared: &std::path::Path,
    dir: &std::path::Path,
    secret: &str,
    now: DateTime<Utc>,
    authorize: impl FnOnce(&Verified) -> Result<(), CliError>,
) -> Result<Verified, CliError> {
    authorize_locked_inner(shared, dir, secret, now, true, authorize)
}

pub(in crate::file_store::ops) fn authorize_locked_without_touch(
    shared: &std::path::Path,
    dir: &std::path::Path,
    secret: &str,
    authorize: impl FnOnce(&Verified) -> Result<(), CliError>,
) -> Result<Verified, CliError> {
    authorize_locked_inner(shared, dir, secret, Utc::now(), false, authorize)
}

fn authorize_locked_inner(
    shared: &std::path::Path,
    dir: &std::path::Path,
    secret: &str,
    now: DateTime<Utc>,
    touch: bool,
    authorize: impl FnOnce(&Verified) -> Result<(), CliError>,
) -> Result<Verified, CliError> {
    let path = connections_path(dir);
    let mut connections: ConnectionsFile = load(shared, &path)?;
    let digest = digest_of(secret.trim());
    let Some(record) = connections
        .connections
        .iter_mut()
        .find(|c| c.secret_digest == digest)
    else {
        return Err(CliError::NotConnected);
    };
    if !is_active(record) {
        return Err(CliError::NotConnected);
    }
    // A record is an agent's (with an agent) or an orchestrator's (with none); any other mix is
    // not trusted as either.
    let consistent = match record.role {
        ConnectionRole::Agent => record.agent_id.is_some(),
        ConnectionRole::Orchestrator => record.agent_id.is_none(),
    };
    if !consistent {
        return Err(CliError::NotConnected);
    }
    let verified = Verified {
        connection_id: record.id.clone(),
        role: record.role,
        agent_id: record.agent_id.clone(),
        run: record.run.clone(),
    };
    authorize(&verified)?;
    if touch && now - record.last_activity_at >= Duration::seconds(TOUCH_INTERVAL_SECONDS) {
        record.last_activity_at = now;
        save_connections(shared, dir, &connections)?;
    }
    Ok(verified)
}
