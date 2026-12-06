//! Access to the shared files for the routers: blocking file work, the index,
//! and the IDs in a URL.

use std::sync::Arc;

use axum::http::HeaderMap;

use super::AppState;
use super::guard::header_text;
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::business::store::FileStore;
use crate::business::store::index::ProjectEntry;

/// Run `work` on the shared files on a blocking thread.
pub(crate) async fn with_files<T: Send + 'static>(
    state: &AppState,
    work: impl FnOnce(FileStore) -> Result<T, CliError> + Send + 'static,
) -> Result<T, CliError> {
    let shared = state.shared.clone();
    // The blocking thread is not the request's task: an orchestrator's request is carried over.
    let orchestrator = super::api::by_orchestrator();
    tokio::task::spawn_blocking(move || {
        let _mark = crate::business::store::writer::enter(orchestrator);
        work(FileStore::open(&shared))
    })
    .await
    .map_err(|e| CliError::DatabaseError {
        reason: format!("The file task failed: {e}"),
    })?
}

/// Carry a browser's selected language explicitly into one blocking file operation.
pub(crate) async fn with_request_files<T: Send + 'static>(
    state: &AppState,
    headers: &HeaderMap,
    work: impl FnOnce(FileStore) -> Result<T, CliError> + Send + 'static,
) -> Result<T, CliError> {
    let files = RequestFiles::of(state, headers);
    tokio::task::spawn_blocking(move || files.run(work))
        .await
        .map_err(|e| CliError::DatabaseError {
            reason: format!("The file task failed: {e}"),
        })?
}

/// What a request carries into a file operation (the browser's selected language, and whether
/// an orchestrator made it), for an operation on a blocking thread the caller runs itself.
pub(crate) struct RequestFiles {
    shared: std::path::PathBuf,
    language: Option<crate::business::store::history_language::HistoryLanguage>,
    orchestrator: bool,
}

impl RequestFiles {
    /// Read on the request's own task.
    pub(crate) fn of(state: &AppState, headers: &HeaderMap) -> Self {
        Self {
            shared: state.shared.clone(),
            language: header_text(headers, crate::header_name!("language"))
                .and_then(crate::business::store::history_language::HistoryLanguage::from_setting),
            orchestrator: super::api::by_orchestrator(),
        }
    }

    /// Run `work` on the shared files as the request.
    pub(crate) fn run<T>(&self, work: impl FnOnce(FileStore) -> T) -> T {
        let _mark = crate::business::store::writer::enter(self.orchestrator);
        work(FileStore::open(&self.shared).with_history_language(self.language))
    }
}

/// After a save made by this server, read the shared files again before the
/// answer goes out, so the next read agrees with it. The changes the reload
/// finds are announced, as for every other reload.
pub(crate) fn refresh_index(state: &AppState) {
    let mut index = state.index.write().unwrap_or_else(|e| e.into_inner());
    let _ = index.reload_all(&state.shared);
    let found = index.take_changes();
    drop(index);
    for set in found {
        state.changed.publish(set);
    }
}

/// The project named in the URL. The URL is a name for a project, never a
/// credential: an ID that is not well formed is `invalid_value`.
pub(crate) fn parse_project_id(raw: &str) -> Result<ProjectId, CliError> {
    raw.parse()
}

/// The project's index entry as its last good read, or the error of a defective
/// project. A project that is not in the index is `project_not_found`.
pub(crate) fn indexed_view(
    state: &AppState,
    id: &ProjectId,
) -> Result<Arc<crate::business::store::reader::ProjectSnapshot>, CliError> {
    indexed_view_in(&state.shared, &state.index, id)
}

pub(crate) fn indexed_view_in(
    shared: &std::path::Path,
    index: &std::sync::RwLock<crate::business::store::index::ProjectIndex>,
    id: &ProjectId,
) -> Result<Arc<crate::business::store::reader::ProjectSnapshot>, CliError> {
    indexed_ready_in(shared, index, id, |entry| match entry {
        ProjectEntry::Ready { view, .. } => Some(view.clone()),
        ProjectEntry::Invalid { .. } => None,
    })
}

/// The Summary projection of a project, from the index. The files are not read.
pub(crate) fn indexed_projection_in(
    shared: &std::path::Path,
    index: &std::sync::RwLock<crate::business::store::index::ProjectIndex>,
    id: &ProjectId,
) -> Result<Arc<crate::business::store::projection::Projection>, CliError> {
    indexed_ready_in(shared, index, id, |entry| match entry {
        ProjectEntry::Ready { projection, .. } => Some(projection.clone()),
        ProjectEntry::Invalid { .. } => None,
    })
}

/// Something from the index entry of a readable project; the errors of a project that is gone
/// or defective otherwise.
fn indexed_ready_in<T>(
    shared: &std::path::Path,
    index: &std::sync::RwLock<crate::business::store::index::ProjectIndex>,
    id: &ProjectId,
    pick: impl FnOnce(&ProjectEntry) -> Option<T>,
) -> Result<T, CliError> {
    // A folder that is gone is a deleted project, even before the watcher reloads.
    if !crate::business::store::layout::project_dir(shared, id).is_dir() {
        return Err(CliError::ProjectNotFound {
            project: id.to_string(),
        });
    }
    // A folder that is new is a created project, even before the watcher reloads. The
    // project list reads the files, so it names a project the CLI has just created; read the
    // project now, or a page opened on it gets `project_not_found` for a project the list
    // shows. A new project folder is complete when it appears (it is renamed into place).
    // The changes this read finds stay pending and go out with the watcher's next reload.
    let known = index
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .entry(id)
        .is_some();
    if !known {
        let mut writer = index.write().unwrap_or_else(|e| e.into_inner());
        if writer.entry(id).is_none() {
            writer.reload_project(shared, id);
        }
    }
    let index = index.read().unwrap_or_else(|e| e.into_inner());
    let entry = index.entry(id).ok_or_else(|| CliError::ProjectNotFound {
        project: id.to_string(),
    })?;
    if let Some(found) = pick(entry) {
        return Ok(found);
    }
    match entry {
        ProjectEntry::Invalid { error, .. } => Err(match error {
            CliError::FileInvalid {
                file,
                field,
                reason,
            } => CliError::FileInvalid {
                file: file.clone(),
                field: field.clone(),
                reason: reason.clone(),
            },
            other => CliError::FileError {
                action: crate::error::FileAction::Read,
                file: id.to_string(),
                reason: other.reason(),
            },
        }),
        ProjectEntry::Ready { .. } => Err(CliError::ProjectNotFound {
            project: id.to_string(),
        }),
    }
}

/// The bytes of a file the store has already checked the path of.
pub(crate) fn read_checked(store: &FileStore, path: &std::path::Path) -> Result<Vec<u8>, CliError> {
    let label = crate::business::store::layout::shared_label(store.shared_dir(), path);
    crate::business::store::io::read_bytes(path, &label)
}
