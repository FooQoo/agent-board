//! Whether the chat above a hook is one the user approved as an orchestrator of a project.

use crate::business::store::FileStore;
use crate::business::store::ops::ConnectionView;
use crate::domain::ProjectId;

/// The active orchestrator connection of `project` that the chat above this process holds: the
/// chat found above the hook kept a secret that opens it. A session the board launched is never
/// one, and a revoked connection or another project's connection is not found.
pub(crate) fn connection(store: &FileStore, project: &ProjectId) -> Option<ConnectionView> {
    if crate::business::store::session_secret::load_secret().is_some() {
        return None;
    }
    let data_dir = store.shared_dir().parent()?;
    let (identity, _) = super::orchestrator_identity::detect().ok()?;
    let secret = super::orchestrator_identity::load_secret(data_dir, &identity)?;
    store
        .orchestrator_connection_of(project, &secret)
        .ok()
        .flatten()
}
