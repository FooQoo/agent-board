//! Orchestrator connections: a session the user approved for their own chat.

use super::*;

/// What the approval recorded about the session.
pub struct NewOrchestrator<'a> {
    pub tool: &'a str,
    pub session_label: &'a str,
    pub session_key: &'a str,
    pub working_folder: &'a str,
    pub process_pid: u32,
    pub process_fingerprint: &'a str,
}

/// Add an orchestrator connection to `connections` under the project lock the caller holds.
/// It revokes only the earlier active orchestrator connection of the same session key; agent
/// connections and their runs are not touched. `store_secret` gets the new secret before
/// anything is saved; the caller saves `connections` afterwards.
pub(super) fn install_orchestrator_connection_locked(
    connections: &mut ConnectionsFile,
    new: &NewOrchestrator<'_>,
    now: DateTime<Utc>,
    store_secret: impl FnOnce(&str) -> Result<(), CliError>,
) -> Result<(ConnectionRecord, String), CliError> {
    let secret = format!("{SECRET_PREFIX}{}", hex(&random_bytes::<24>()?));
    let record = push_orchestrator_locked(
        connections,
        new,
        digest_of(&secret),
        None,
        now,
        &|c: &ConnectionRecord| c.session_key.as_deref() == Some(new.session_key),
    )?;
    store_secret(&secret)?;
    Ok((record, secret))
}

/// Add an orchestrator connection whose secret digest is already known, and revoke the earlier
/// active orchestrator connections for which `same` holds.
pub(super) fn push_orchestrator_locked(
    connections: &mut ConnectionsFile,
    new: &NewOrchestrator<'_>,
    secret_digest: String,
    approved_via: Option<&str>,
    now: DateTime<Utc>,
    same: &dyn Fn(&ConnectionRecord) -> bool,
) -> Result<ConnectionRecord, CliError> {
    let id = format!("C-{}", hex(&random_bytes::<6>()?));
    for old in connections
        .connections
        .iter_mut()
        .filter(|c| c.role == ConnectionRole::Orchestrator && is_active(c) && same(c))
    {
        old.revoked_at = Some(now);
        old.replaced_by = Some(id.clone());
    }
    let record = ConnectionRecord {
        id,
        role: ConnectionRole::Orchestrator,
        agent_id: None,
        secret_digest,
        tool: new.tool.to_string(),
        session_label: new.session_label.to_string(),
        session_key: Some(new.session_key.to_string()),
        working_folder: Some(new.working_folder.to_string()),
        process_pid: Some(new.process_pid),
        process_fingerprint: Some(new.process_fingerprint.to_string()),
        approved_at: Some(now),
        approved_via: approved_via.map(str::to_string),
        issued_at: now,
        last_activity_at: now,
        revoked_at: None,
        replaced_by: None,
        run: None,
    };
    connections.connections.push(record.clone());
    Ok(record)
}

impl FileStore {
    /// Record a connection the user approved for their own chat. The approval itself is checked by
    /// the caller. The secret is returned once; only its digest is kept.
    pub fn open_orchestrator_connection(
        &self,
        project: &ProjectId,
        new: &NewOrchestrator<'_>,
        now: DateTime<Utc>,
    ) -> Result<OrchestratorConnected, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let (record, secret) =
            install_orchestrator_connection_locked(&mut connections, new, stamp(now), |_| Ok(()))?;
        save(shared, &connections_path(&dir), &connections)?;
        Ok(OrchestratorConnected {
            connection: ConnectionView::from(&record),
            secret,
        })
    }
}

impl FileStore {
    /// The active orchestrator connection the secret belongs to, without recording activity.
    pub fn orchestrator_connection_of(
        &self,
        project: &ProjectId,
        secret: &str,
    ) -> Result<Option<ConnectionView>, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let digest = digest_of(secret);
        Ok(connections
            .connections
            .iter()
            .find(|c| {
                c.role == ConnectionRole::Orchestrator && is_active(c) && c.secret_digest == digest
            })
            .map(ConnectionView::from))
    }

    /// End the orchestrator connection the secret belongs to. Returns whether one was active.
    pub fn end_orchestrator_connection(
        &self,
        project: &ProjectId,
        secret: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let digest = digest_of(secret);
        let Some(record) = connections.connections.iter_mut().find(|c| {
            c.role == ConnectionRole::Orchestrator && is_active(c) && c.secret_digest == digest
        }) else {
            return Ok(false);
        };
        record.revoked_at = Some(stamp(now));
        save(shared, &connections_path(&dir), &connections)?;
        Ok(true)
    }
}
