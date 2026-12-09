//! The project a folder works on, worktrees included. A folder a person bound is in
//! the folder bindings (`business::store::bindings`); a card's git worktree belongs to the card's project
//! for as long as its row in `agboard.db` says the worktree exists, so the hook and the
//! `agboard` command find the project from inside it. Nothing about a worktree is stored twice:
//! when a worktree is removed, however that happens, it stops resolving.

use std::path::Path;

use rusqlite::Connection;

use crate::business::store::FileStore;
use crate::business::store::bindings::{Binding, ResolvedBinding};
use crate::domain::{ProjectId, ProjectMeta};
use crate::error::CliError;
use crate::system::runs::state::open_read_only;

/// The binding that governs `start`, a card's worktree counted as a folder of its project
/// (`FileStore::resolve_binding_among`).
pub fn resolve_binding(
    store: &FileStore,
    start: &Path,
) -> Result<Option<ResolvedBinding>, CliError> {
    store.resolve_binding_among(start, &worktree_bindings(store.shared_dir()))
}

/// The project a folder works on, a card's worktree counted as a folder of its project
/// (`FileStore::project_for_folder_among`).
pub fn project_for_folder(store: &FileStore, start: &Path) -> Result<ProjectMeta, CliError> {
    store.project_for_folder_among(start, &worktree_bindings(store.shared_dir()))
}

/// The worktree folders that exist now, each with its card's project. A database that does not
/// exist or cannot be read has none, so a bound folder still resolves as it did.
pub fn worktree_bindings(shared: &Path) -> Vec<Binding> {
    let database = crate::system::mode::data_dir_of(shared).join(crate::brand::DB_FILE);
    open_read_only(&database)
        .and_then(|connection| read(&connection).ok())
        .unwrap_or_default()
}

/// A worktree exists from its creation until its removal is finished. A failed one has no folder
/// unless it is made again, and then it is no longer failed.
fn read(connection: &Connection) -> rusqlite::Result<Vec<Binding>> {
    let mut statement = connection.prepare(
        "SELECT project_id, path FROM board_worktrees
         WHERE mode = 'worktree' AND state NOT IN ('removed', 'failed')",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut bindings = Vec::new();
    for row in rows {
        let (project, path) = row?;
        if let Ok(project_id) = project.parse::<ProjectId>() {
            bindings.push(Binding {
                project_id,
                folder: path.into(),
            });
        }
    }
    Ok(bindings)
}
