//! Deleting a task folder.

use crate::business::store::FileStore;
use crate::business::store::reader;
use crate::domain::ProjectId;
use crate::error::CliError;

use crate::business::store::ops::lock_project;
use crate::business::store::ops::save::delete_task_folder;

/// Which tasks a delete may remove. The entrance says which: the board deletes only from the
/// archive, and the command line, after a person confirmed it, deletes any task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteScope {
    /// Only an archived task; any other is `task_not_archived`.
    Archived,
    /// Any task. The caller has asked a person to confirm.
    Confirmed,
}

impl FileStore {
    /// Delete a task's folder, within `scope`: the one delete of the board and the command line.
    /// Confirmation is the caller's job.
    pub fn delete_task(
        &self,
        project: &ProjectId,
        id: i64,
        scope: DeleteScope,
    ) -> Result<(), CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        // A confirmed delete reads nothing, so it also removes a task whose files are broken.
        if scope == DeleteScope::Archived
            && reader::read_task_strict(shared, project, id)?
                .archived_at
                .is_none()
        {
            return Err(CliError::TaskNotArchived { id });
        }
        delete_task_folder(shared, &project_dir, id)
    }
}
