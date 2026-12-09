//! Creating a task.

use std::path::Path;

use chrono::{DateTime, Utc};

use crate::business::store::FileStore;
use crate::business::store::frontmatter;
use crate::business::store::history::{ParseMode, compose_task, parse_task};
use crate::business::store::history_language::HistoryLanguage;
use crate::business::store::io;
use crate::business::store::layout;
use crate::business::store::model::{TaskFile, TaskView};
use crate::business::store::reader;
use crate::business::store::validate;
use crate::domain::{Column, NewTask, ProjectId, RunState, validate_title};
use crate::error::CliError;

use super::{normalize_description, view};
use crate::business::epics::set_epic_in;
use crate::business::store::ops::save::create_task_folder;
use crate::business::store::ops::{
    HistoryKind, Transition, lane_end, lock_project, save_project, stamp, transition_event,
};
use crate::business::versions::names::{apply_version_in, current_release, plan_release_in};

/// Where a new task goes: its lane, and the epic and planned version it starts with.
pub(super) struct Placement {
    pub lane: Column,
    pub epic: Option<String>,
    pub plan: Option<String>,
    /// The plan was removed on purpose (`--unplanned`): a card created in Todo stays unplanned.
    pub keep_unplanned: bool,
}

/// The `TASK.md` of a new task: `body` with the creation history composed in, result plans given
/// their IDs, and the planned version written.
pub(in crate::business) fn new_task_markdown(
    shared: &Path,
    project_dir: &Path,
    task: &TaskFile,
    body: &str,
) -> Result<String, CliError> {
    let label = layout::shared_label(shared, &layout::task_dir(project_dir, task.id));
    let invalid = |defect: validate::Defect| CliError::FileInvalid {
        file: format!("{label}/TASK.md"),
        field: defect.field,
        reason: defect.reason,
    };
    let parsed = parse_task(body, ParseMode::NewInput);
    if let Some(defect) = parsed.history_defects.first() {
        return Err(invalid(defect.clone()));
    }
    let body = compose_task(body, &parsed.body, None, &task.history).map_err(&invalid)?;
    // Result plans without an ID get one before the file is written.
    let body = frontmatter::normalize_result_plans(&body).map_err(&invalid)?;
    // The plan lives in the TASK.md frontmatter, so a task created with one writes the key.
    match task.planned_version.as_deref() {
        Some(version) => {
            frontmatter::compose_planned_version(&body, Some(version)).map_err(invalid)
        }
        None => Ok(body),
    }
}

/// What a new task is created from; every other field starts empty.
pub(in crate::business) struct NewTaskFields {
    pub id: i64,
    pub title: String,
    pub assignee: crate::domain::Assignee,
    pub lane: Column,
    pub position: i64,
    pub at: DateTime<Utc>,
    pub agent_id: Option<String>,
    pub language: HistoryLanguage,
}

/// A new task in `lane`, idle, with its creation entry as its only history.
pub(in crate::business) fn new_task_file(fields: NewTaskFields) -> Result<TaskFile, CliError> {
    let NewTaskFields {
        id,
        title,
        assignee,
        lane,
        position,
        at,
        agent_id,
        language,
    } = fields;
    Ok(TaskFile {
        format_version: layout::TASK_FORMAT_VERSION,
        id,
        title,
        assignee,
        epic_id: None,
        task_status: lane,
        agent_status: RunState::Idle,
        position,
        draft: None,
        archived_at: None,
        request_answers: Vec::new(),
        created_at: at,
        updated_at: at,
        agent_status_changed_at: at,
        task_status_changed_at: at,
        attachments: Vec::new(),
        results: Vec::new(),
        simple_request: None,
        onboarding_sample: None,
        planned_version: None,
        held_final: None,
        plan_request_id: None,
        release_notes_version: None,
        agent_id,
        assignment_generation: 1,
        run_connection_id: None,
        content_digest: None,
        external_edit: false,
        release_completed_at: None,
        history: vec![transition_event(Transition {
            language,
            kind: HistoryKind::Created,
            reason: None,
            from_task: None,
            to_task: lane,
            from_agent: None,
            to_agent: RunState::Idle,
            at,
        })?],
    })
}

impl FileStore {
    /// Create a task at the end of its lane: Todo, or the Backlog for a task an
    /// agent creates (which must say how far the work is handed over). The number is reserved in
    /// `project.json` before the task folder is written, so a failed write
    /// leaves a gap in the numbers and never reuses one. A body that is not
    /// given (empty or blank) gets the TASK.md template.
    pub fn create_task(
        &self,
        project: &ProjectId,
        new: NewTask,
        now: DateTime<Utc>,
    ) -> Result<TaskView, CliError> {
        self.create_task_in(project, new, Column::Todo, now)
    }

    /// Create a task at the end of the Backlog: a plan that must not be started
    /// until a person sends it to Todo.
    pub fn create_task_in_backlog(
        &self,
        project: &ProjectId,
        new: NewTask,
        now: DateTime<Utc>,
    ) -> Result<TaskView, CliError> {
        self.create_task_in(project, new, Column::Backlog, now)
    }

    fn create_task_in(
        &self,
        project: &ProjectId,
        new: NewTask,
        lane: Column,
        now: DateTime<Utc>,
    ) -> Result<TaskView, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        self.create_task_locked(&project_dir, project, new, lane, None, now)
    }

    /// Create a task while the caller holds the project's write lock. `release_notes_version`
    /// marks the card that creating a version issues; that card is also planned for that version.
    pub(in crate::business) fn create_task_locked(
        &self,
        project_dir: &Path,
        project: &ProjectId,
        new: NewTask,
        lane: Column,
        release_notes_version: Option<String>,
        now: DateTime<Utc>,
    ) -> Result<TaskView, CliError> {
        let placement = Placement {
            lane,
            epic: None,
            plan: None,
            keep_unplanned: false,
        };
        self.create_task_locked_with(
            project_dir,
            project,
            new,
            placement,
            release_notes_version,
            now,
        )
    }

    /// [`FileStore::create_task_locked`] with the epic and the planned version, checked by the
    /// caller, set in the same save.
    pub(super) fn create_task_locked_with(
        &self,
        project_dir: &Path,
        project: &ProjectId,
        new: NewTask,
        placement: Placement,
        release_notes_version: Option<String>,
        now: DateTime<Utc>,
    ) -> Result<TaskView, CliError> {
        let lane = placement.lane;
        let title = validate_title(&new.title)?;
        let description = normalize_description(&new.description)?;
        let shared = self.shared_dir();
        let mut file = reader::read_project_file(shared, project)?;
        let id = file.next_task_id;
        let body = if description.trim().is_empty() {
            validate::task_template()
        } else {
            description
        };
        let label =
            layout::shared_label(shared, &layout::task_md(&layout::task_dir(project_dir, id)));
        validate::ensure_task_body(&body, &label)?;
        let position = lane_end(shared, project, lane)?;
        let at = stamp(now);
        let language = self
            .explicit_language()
            .unwrap_or_else(|| HistoryLanguage::infer(&body, &title));
        // A card created straight in Todo or Doing is sent at once, so it needs what a send needs.
        let body = if lane != Column::Backlog && new.assignee == crate::domain::Assignee::Ai {
            super::ready::ready_text(id, &body, language)?.unwrap_or(body)
        } else {
            body
        };
        let agent_id = if new.assignee == crate::domain::Assignee::Ai {
            crate::business::store::ops::assignment::new_task_agent_id_locked(
                shared,
                project_dir,
                language,
                now,
            )?
        } else {
            None
        };
        // A task the planning session of a request creates is that request's, read from the
        // session's connection under the lock and saved with the task itself.
        let plan_request_id =
            crate::business::store::ops::assignment::session_request_locked(shared, project_dir);
        let mut task = TaskFile {
            draft: new.draft,
            planned_version: release_notes_version.clone(),
            release_notes_version,
            plan_request_id,
            ..new_task_file(NewTaskFields {
                id,
                title,
                assignee: new.assignee,
                lane,
                position,
                at,
                agent_id,
                language,
            })?
        };
        if placement.epic.is_some() {
            set_epic_in(&mut task, placement.epic, language, now)?;
        }
        if placement.plan.is_some() {
            apply_version_in(&mut task, placement.plan, language, now)?;
        }
        // A card created straight in Todo without a plan is planned for the release version now,
        // unless the plan was removed on purpose or the description names one.
        let named_in_text = frontmatter::planned_version_of(&body).is_ok_and(|v| v.is_some());
        if lane == Column::Todo && !placement.keep_unplanned && !named_in_text {
            let release = current_release(shared, project)?;
            plan_release_in(&mut task, release.as_deref(), language, now)?;
        }
        file.next_task_id = id
            .checked_add(1)
            .ok_or_else(|| io::write_error("project.json", "The task number overflowed."))?;
        save_project(shared, project_dir, &file)?;
        let markdown = new_task_markdown(shared, project_dir, &task, &body)?;
        create_task_folder(shared, project_dir, &task, &markdown, &[])?;
        view(shared, project, id)
    }
}
