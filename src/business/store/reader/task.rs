//! Reading tasks: the lenient snapshot read and the strict reads.

use super::{
    epics::read_epics,
    files::{file_time, parse_task_metadata, problem_of},
    project::project_dir_checked,
};
use std::{fs, path::Path};

use chrono::{DateTime, Utc};

use crate::business::decisions::record::{self, QaIndex};
use crate::business::store::frontmatter;
use crate::business::store::history::{ParseMode, parse_task};
use crate::business::store::io;
use crate::business::store::lock::WriteLock;
use crate::business::store::model::{
    EpicView, Problem, ResultPlanView, TaskEpic, TaskFile, TaskMetadata, TaskView,
};
use crate::business::store::transaction;
use crate::business::store::validate;
use crate::business::store::{layout, records};
use crate::domain::ProjectId;
use crate::error::CliError;

/// A task that was read leniently: its view and the defects of its text.
pub(crate) struct TaskLoad {
    pub view: TaskView,
    pub problems: Vec<Problem>,
}

/// The task IDs of a project, in ascending order. Only folders with canonical
/// names count; a temporary folder or a stray file is ignored.
pub(crate) fn task_ids(project_dir: &Path) -> Result<Vec<i64>, CliError> {
    let tasks = layout::tasks_dir(project_dir);
    if !tasks.is_dir() {
        return Ok(Vec::new());
    }
    let label = layout::project_label(project_dir, &tasks);
    let entries = fs::read_dir(&tasks).map_err(|e| io::read_error(&label, e))?;
    let mut ids = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| io::read_error(&label, e))?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name();
        if let Some(id) = name.to_str().and_then(layout::parse_task_dir) {
            ids.push(id);
        }
    }
    ids.sort_unstable();
    Ok(ids)
}

/// Read a task for a snapshot. A defect in `task.json` fails the task, and
/// the caller reports it as problems. A defect in TASK.md returns the text.
pub(crate) fn read_task_lenient(
    shared: &Path,
    project_id: &ProjectId,
    task_id: i64,
) -> Result<TaskLoad, Vec<Problem>> {
    let project_dir = layout::project_dir(shared, project_id);
    let dir = layout::task_dir(&project_dir, task_id);
    let json_path = layout::task_json(&dir);
    let json_label = layout::shared_label(shared, &json_path);
    let metadata: TaskMetadata = match records::task_bytes(&project_dir, task_id, &json_label)
        .and_then(|bytes| parse_task_metadata(&bytes, &json_label))
    {
        Ok(metadata) => metadata,
        Err(error) => return Err(vec![problem_of(error)]),
    };
    let task = metadata.with_history(Vec::new());
    let defects = validate::check_task_metadata(&task, task_id);
    if !defects.is_empty() {
        return Err(defects
            .into_iter()
            .map(|d| Problem {
                file: json_label.clone(),
                field: d.field,
                reason: d.reason,
            })
            .collect());
    }
    let md_path = layout::task_md(&dir);
    let md_label = layout::shared_label(shared, &md_path);
    let (description, problems, history, planned_version) = match io::read_text(&md_path, &md_label)
    {
        Ok(text) => {
            let parsed = parse_task(&text, ParseMode::Stored);
            let mut problems = parsed
                .frontmatter_defects
                .iter()
                .chain(&parsed.acceptance_defects)
                .chain(&parsed.questions_defects)
                .chain(&parsed.planned_version_defects)
                .chain(&parsed.result_plans_defects)
                .map(|d| Problem {
                    file: md_label.clone(),
                    field: d.field.clone(),
                    reason: d.reason.clone(),
                })
                .collect::<Vec<_>>();
            problems.extend(parsed.history_defects.iter().map(|d| Problem {
                file: md_label.clone(),
                field: d.field.clone(),
                reason: d.reason.clone(),
            }));
            (text, problems, parsed.history, parsed.planned_version)
        }
        Err(error) => (String::new(), vec![problem_of(error)], Vec::new(), None),
    };
    let registered = task.content_digest.is_some();
    let mut joined = task;
    joined.history = history;
    joined.planned_version = planned_version;
    let view = task_view(joined, description, file_time(&md_path));
    // A task the board never saved is registered only with a valid list of conditions.
    match super::registration::unregistered(registered, &view, &md_label) {
        Some(problem) => Err(problems.into_iter().chain([problem]).collect()),
        None => Ok(TaskLoad { view, problems }),
    }
}

/// Build the task view from its two files. `updatedAt` is the newer of the
/// task's own time and the TASK.md modification time.
pub(crate) fn task_view(
    task: TaskFile,
    description: String,
    body_modified: Option<DateTime<Utc>>,
) -> TaskView {
    let updated_at = body_modified.map_or(task.updated_at, |m| m.max(task.updated_at));
    let parts = frontmatter::parse(&description);
    let questions = frontmatter::questions_of(&description);
    let (result_plans, plan_defects) = frontmatter::result_plans_of(&description, true);
    let result_plans = result_plans
        .into_iter()
        .map(|plan| ResultPlanView {
            delivered_result_version: task
                .results
                .iter()
                .filter(|r| r.plan_id.as_deref() == Some(plan.id.as_str()))
                .map(|r| r.version)
                .min(),
            plan,
        })
        .collect();
    TaskView {
        id: task.id,
        title: task.title,
        description,
        body: parts.body,
        acceptance: parts.acceptance,
        acceptance_error: !parts.defects.is_empty(),
        result_plans,
        result_plans_error: !plan_defects.is_empty(),
        assignee: task.assignee,
        epic_id: task.epic_id,
        epic: None,
        task_status: task.task_status,
        position: task.position,
        agent_status: task.agent_status,
        draft: task.draft,
        questions_error: questions.is_err(),
        question_ids: questions.unwrap_or_default(),
        open_question_ids: Vec::new(),
        awaiting_answer: false,
        pending_request_id: None,
        pending_reason: None,
        pending_choices: Vec::new(),
        archived_at: task.archived_at,
        attachments: task.attachments,
        results: task.results,
        created_at: task.created_at,
        updated_at,
        agent_status_changed_at: task.agent_status_changed_at,
        run_state: None,
        task_status_changed_at: task.task_status_changed_at,
        onboarding_sample: task.onboarding_sample,
        planned_version: task.planned_version,
        plan_request_id: task.plan_request_id,
        agent_id: task.agent_id,
        assignment_generation: task.assignment_generation,
        run_connection_id: task.run_connection_id,
        external_edit: task.external_edit,
        history: task.history,
    }
}

/// Resolve the epic of a task from the epics of its project. An epic ID that
/// names no epic leaves the task with no epic.
pub(crate) fn attach_epic(view: &mut TaskView, epics: &[EpicView]) {
    view.epic = view
        .epic_id
        .as_deref()
        .and_then(|id| epics.iter().find(|epic| epic.id.as_str() == id))
        .map(|epic| TaskEpic {
            id: epic.id.clone(),
            name: epic.name.clone(),
            color: epic.color.clone(),
        });
}

/// Read and check `task.json` of one task. A missing task is `task_not_found`;
/// a defect in the file is `file_invalid` with the shared-relative path.
/// This reads workflow metadata independently of TASK.md history.
pub(crate) fn read_task_metadata_strict(
    shared: &Path,
    project_id: &ProjectId,
    task_id: i64,
) -> Result<TaskFile, CliError> {
    let project_dir = project_dir_checked(shared, project_id)?;
    let dir = layout::task_dir(&project_dir, task_id);
    if !dir.is_dir() {
        return Err(CliError::TaskNotFound { id: task_id });
    }
    let path = layout::task_json(&dir);
    let label = layout::shared_label(shared, &path);
    let bytes = records::task_bytes(&project_dir, task_id, &label)?;
    let metadata: TaskMetadata = parse_task_metadata(&bytes, &label)?;
    let task = metadata.with_history(Vec::new());
    if let Some(d) = validate::check_task_metadata(&task, task_id)
        .into_iter()
        .next()
    {
        return Err(CliError::FileInvalid {
            file: label,
            field: d.field,
            reason: d.reason,
        });
    }
    Ok(task)
}

/// Join validated task metadata with the canonical TASK.md history.
pub(crate) fn read_task_strict(
    shared: &Path,
    project_id: &ProjectId,
    task_id: i64,
) -> Result<TaskFile, CliError> {
    let task = read_task_metadata_strict(shared, project_id, task_id)?;
    let dir = layout::task_dir(&layout::project_dir(shared, project_id), task_id);
    let md_path = layout::task_md(&dir);
    let md_label = layout::shared_label(shared, &md_path);
    let text = io::read_text(&md_path, &md_label)?;
    let parsed = parse_task(&text, ParseMode::Stored);
    if let Some(defect) = parsed.history_defects.first() {
        return Err(CliError::FileInvalid {
            file: md_label,
            field: defect.field.clone(),
            reason: defect.reason.clone(),
        });
    }
    let mut joined = task;
    joined.history = parsed.history;
    joined.planned_version = parsed.planned_version;
    Ok(joined)
}

/// The text of a task's TASK.md.
pub(crate) fn read_body(
    shared: &Path,
    project_id: &ProjectId,
    task_id: i64,
) -> Result<String, CliError> {
    let project_dir = project_dir_checked(shared, project_id)?;
    let path = layout::task_md(&layout::task_dir(&project_dir, task_id));
    io::read_text(&path, &layout::shared_label(shared, &path))
}

/// One task, read strictly: `task.json` must pass, and TASK.md must be readable.
pub fn read_task(
    shared: &Path,
    project_id: &ProjectId,
    task_id: i64,
) -> Result<TaskView, CliError> {
    let project_dir = project_dir_checked(shared, project_id)?;
    let _lock = WriteLock::acquire(&layout::write_lock(&project_dir))?;
    transaction::recover_locked(&project_dir)?;
    read_task_locked(shared, project_id, task_id)
}

/// Read one task while the caller already holds its project lock.
pub(crate) fn read_task_locked(
    shared: &Path,
    project_id: &ProjectId,
    task_id: i64,
) -> Result<TaskView, CliError> {
    let task = read_task_strict(shared, project_id, task_id)?;
    let body = read_body(shared, project_id, task_id)?;
    let project_dir = layout::project_dir(shared, project_id);
    let md_path = layout::task_md(&layout::task_dir(&project_dir, task_id));
    let mut view = task_view(task, body, file_time(&md_path));
    let agents = crate::business::store::ops::registered_agents(shared, &project_dir);
    super::snapshot::fill_card_agent(&mut view, &agents);
    attach_epic(&mut view, &read_epics(shared, &project_dir).0);
    record::apply(&mut view, &QaIndex::load(shared, &project_dir)?);
    Ok(view)
}
