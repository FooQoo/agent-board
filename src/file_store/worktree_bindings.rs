//! The folders of a card's git worktree, bound to the card's project while the worktree exists.
//! They live in `bindings.json` beside the project's own folders, flagged as worktrees, so the
//! hook and the `agboard` command resolve the project from inside a worktree but a run never takes
//! one for the project's workspace (see `resolve_project`).

use std::path::Path;

use super::FileStore;
use super::bindings::Binding;
use super::lock::WriteLock;
use crate::domain::ProjectId;
use crate::error::CliError;

impl FileStore {
    /// Binds the worktree folder (canonical) to a project. Binding it again changes nothing.
    pub fn bind_worktree(&self, id: &ProjectId, folder: &Path) -> Result<(), CliError> {
        let _lock = WriteLock::acquire(&self.bindings_lock_path())?;
        let mut bindings = self.bindings()?;
        if bindings
            .iter()
            .any(|b| b.folder == folder && b.project_id == *id)
        {
            return Ok(());
        }
        bindings.retain(|b| b.folder != folder);
        bindings.push(Binding {
            project_id: id.clone(),
            folder: folder.to_path_buf(),
            worktree: true,
        });
        self.write_bindings(&bindings)
    }

    /// Forgets a worktree folder. A folder that is not a worktree binding is left alone.
    pub fn unbind_worktree(&self, folder: &Path) -> Result<(), CliError> {
        let _lock = WriteLock::acquire(&self.bindings_lock_path())?;
        let mut bindings = self.bindings()?;
        let before = bindings.len();
        bindings.retain(|b| !(b.worktree && b.folder == folder));
        if bindings.len() == before {
            return Ok(());
        }
        self.write_bindings(&bindings)
    }
}
