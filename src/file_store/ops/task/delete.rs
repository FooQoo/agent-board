//! Deleting a task folder.

use crate::domain::ProjectId;
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::reader;

use super::super::lock_project;
use super::super::save::delete_task_folder;

impl FileStore {
    /// Delete an archived task's folder. Confirmation is the caller's job.
    pub fn delete_archived_task(&self, project: &ProjectId, id: i64) -> Result<(), CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let task = reader::read_task_strict(shared, project, id)?;
        if task.archived_at.is_none() {
            return Err(CliError::TaskNotArchived { id });
        }
        delete_task_folder(shared, &project_dir, id)
    }

    /// Delete any task's folder. The CLI asks for its own confirmation; the Web API deletes only
    /// archived tasks.
    pub fn delete_task(&self, project: &ProjectId, id: i64) -> Result<(), CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        delete_task_folder(shared, &project_dir, id)
    }
}
