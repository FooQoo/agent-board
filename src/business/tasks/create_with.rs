//! The one create of the board and the command line: a task with its epic and planned version,
//! in one save.

use chrono::{DateTime, Utc};

use crate::business::store::FileStore;
use crate::business::store::model::TaskView;
use crate::business::store::validate::EpicId;
use crate::business::versions::VersionChoice;
use crate::domain::{Actor, Column, NewTask, ProjectId, validate_title};
use crate::error::CliError;

use super::create::Placement;
use super::normalize_description;
use crate::business::epics::read_epic_file;
use crate::business::store::ops::lock_project;
use crate::business::versions::names::resolve;

/// A task to create with everything the board and the command line can give it at once: the
/// lane, the epic, and the planned version. The conditions and the planned results are in the
/// description's frontmatter.
pub struct TaskCreate {
    pub task: NewTask,
    pub lane: Column,
    pub epic: Option<EpicId>,
    pub plan: Option<VersionChoice>,
}

impl FileStore {
    /// Create a task in one save: the one create of the board and the command line. Everything is
    /// checked before the number is reserved, so a refusal creates nothing: the title and
    /// description limits, for an agent the saved language, the epic, and the planned version.
    /// The epic and the version are recorded in the history as they are when set later.
    pub fn create_task_with(
        &self,
        project: &ProjectId,
        create: TaskCreate,
        now: DateTime<Utc>,
    ) -> Result<TaskView, CliError> {
        let title = validate_title(&create.task.title)?;
        normalize_description(&create.task.description)?;
        if create.task.actor == Actor::Ai {
            let shared = self.shared_dir();
            crate::content_language::ensure(shared, &[&title])?;
            crate::content_language::ensure_document(
                shared,
                [create.task.description.as_str()],
                None,
            )?;
        }
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        if let Some(epic) = &create.epic {
            read_epic_file(shared, project, epic)?;
        }
        let keep_unplanned = create.plan == Some(VersionChoice::Unset);
        let plan = match &create.plan {
            Some(choice) => resolve(shared, project, choice)?,
            None => None,
        };
        self.create_task_locked_with(
            &project_dir,
            project,
            create.task,
            Placement {
                lane: create.lane,
                epic: create.epic.map(|id| id.to_string()),
                plan,
                keep_unplanned,
            },
            None,
            now,
        )
    }
}
