//! Listing, ending, and sweeping orchestrator connections.

use super::orchestrator_approve::{
    ORCHESTRATOR_IDLE_HOURS, OrchestratorView, data_dir, is_orchestrator,
};
use super::*;
use crate::foundation::process;

impl FileStore {
    /// The ID of the active orchestrator connection the secret belongs to, recording its activity
    /// (at most every `TOUCH_INTERVAL_SECONDS`). `None` when no active connection has the secret.
    pub fn verify_orchestrator(
        &self,
        project: &ProjectId,
        secret: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<String>, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let digest = digest_of(secret);
        let at = stamp(now);
        let Some(record) = connections
            .connections
            .iter_mut()
            .find(|c| is_orchestrator(c) && c.secret_digest == digest)
        else {
            return Ok(None);
        };
        let id = record.id.clone();
        if at - record.last_activity_at >= Duration::seconds(TOUCH_INTERVAL_SECONDS) {
            record.last_activity_at = at;
            save_connections(shared, &dir, &connections)?;
        }
        Ok(Some(id))
    }

    /// The active orchestrator connections of the project, oldest first.
    pub fn orchestrator_connections(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<OrchestratorView>, CliError> {
        let shared = self.shared_dir();
        let dir = reader::project_dir_checked(shared, project)?;
        let connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        Ok(connections
            .connections
            .iter()
            .filter(|c| is_orchestrator(c))
            .map(OrchestratorView::from)
            .collect())
    }

    /// End an orchestrator connection: its secret stops working and its file is deleted.
    /// `None` when no such connection is active.
    pub fn revoke_orchestrator(
        &self,
        project: &ProjectId,
        connection_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<OrchestratorView>, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let target = |c: &ConnectionRecord| c.id == connection_id && is_orchestrator(c);
        let Some(record) = connections.connections.iter().find(|c| target(c)) else {
            return Ok(None);
        };
        let view = OrchestratorView::from(record);
        let secret_of = secret_owner(record);
        revoke_where(&mut connections, stamp(now), None, target);
        save_connections(shared, &dir, &connections)?;
        forget_secrets(shared, secret_of.into_iter());
        Ok(Some(view))
    }

    /// Revoke the orchestrator connections whose chat is gone (another process has its id, or
    /// none) or that show no activity for [`ORCHESTRATOR_IDLE_HOURS`]. Returns their IDs.
    pub fn sweep_orchestrators(
        &self,
        project: &ProjectId,
        now: DateTime<Utc>,
    ) -> Result<Vec<String>, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let mut connections: ConnectionsFile = load(shared, &connections_path(&dir))?;
        let at = stamp(now);
        // A process table that cannot be read at all proves nothing.
        let table_works = process::inspect(1).is_some();
        let mut ended = Vec::new();
        let mut secrets = Vec::new();
        for record in connections
            .connections
            .iter()
            .filter(|c| is_orchestrator(c))
        {
            let idle = at - record.last_activity_at >= Duration::hours(ORCHESTRATOR_IDLE_HOURS);
            let gone = match (record.process_pid, record.process_fingerprint.as_deref()) {
                (Some(pid), Some(fingerprint)) => match process::inspect(pid) {
                    Some(found) => found.zombie || found.fingerprint != fingerprint,
                    None => table_works,
                },
                _ => true,
            };
            if idle || gone {
                ended.push(record.id.clone());
                secrets.extend(secret_owner(record));
            }
        }
        if !ended.is_empty() {
            revoke_where(&mut connections, at, None, |c| {
                is_orchestrator(c) && ended.contains(&c.id)
            });
            save_connections(shared, &dir, &connections)?;
            forget_secrets(shared, secrets.into_iter());
        }
        Ok(ended)
    }
}

fn secret_owner(record: &ConnectionRecord) -> Option<(u32, String)> {
    Some((record.process_pid?, record.process_fingerprint.clone()?))
}

/// Delete the secret files of the chats `owners` name (process id and fingerprint).
fn forget_secrets(shared: &std::path::Path, owners: impl Iterator<Item = (u32, String)>) {
    let data = data_dir(shared);
    for (pid, fingerprint) in owners {
        crate::business::store::session_secret::remove_orchestrator_secret(
            &data,
            pid,
            &fingerprint,
        );
    }
}
