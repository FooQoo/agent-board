//! The project folder, `workspace.json`, the project list and each project's row.

use super::files::parse_file_expected;
use std::path::{Path, PathBuf};

use crate::business::store::io;
use crate::business::store::layout;
use crate::business::store::model::{ProjectRecord, WorkspaceFile};
use crate::business::store::project_rows;
use crate::business::store::validate;
use crate::domain::{ProjectId, ProjectMeta};
use crate::error::CliError;

/// The project folder, or `project_not_found` when it does not exist.
pub fn project_dir_checked(shared: &Path, id: &ProjectId) -> Result<PathBuf, CliError> {
    let dir = layout::project_dir(shared, id);
    if dir.is_dir() {
        Ok(dir)
    } else {
        Err(CliError::ProjectNotFound {
            project: id.to_string(),
        })
    }
}

/// Whether `workspace.json` exists. A present file must pass every check.
pub fn workspace_present(shared: &Path) -> Result<bool, CliError> {
    let path = layout::workspace_file(shared);
    if !path.is_file() {
        return Ok(false);
    }
    let label = layout::shared_label(shared, &path);
    let bytes = io::read_bytes(&path, &label)?;
    let file: WorkspaceFile = parse_workspace(&bytes, &label)?;
    match validate::check_workspace(&file).into_iter().next() {
        None => Ok(true),
        Some(d) => Err(CliError::FileInvalid {
            file: label,
            field: d.field,
            reason: d.reason,
        }),
    }
}

/// Every project, sorted by name (binary order): each row whose folder exists. A row that
/// cannot be read fails the whole list.
pub fn list_projects(shared: &Path) -> Result<Vec<ProjectMeta>, CliError> {
    if !workspace_present(shared)? {
        return Ok(Vec::new());
    }
    let mut projects = Vec::new();
    for row in project_rows::all(shared)? {
        // A project whose folder is gone, as during a deletion, is left out.
        if !layout::project_dir(shared, &row.id).is_dir() {
            continue;
        }
        if let Some(d) = validate::check_project(&row, row.id.as_str())
            .into_iter()
            .next()
        {
            return Err(CliError::FileInvalid {
                file: format!("board_projects/{}", row.id.as_str()),
                field: d.field,
                reason: d.reason,
            });
        }
        projects.push(meta_of(row));
    }
    projects.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(projects)
}

pub(crate) fn meta_of(file: ProjectRecord) -> ProjectMeta {
    ProjectMeta {
        id: file.id,
        name: file.name,
        created_at: file.created_at,
    }
}

/// Read and check the row of a project whose folder exists.
pub fn read_project_file(shared: &Path, id: &ProjectId) -> Result<ProjectRecord, CliError> {
    project_dir_checked(shared, id)?;
    let label = format!("board_projects/{}", id.as_str());
    let Some(row) = project_rows::read(shared, id)? else {
        return Err(CliError::FileInvalid {
            file: label,
            field: String::new(),
            reason: "The project folder has no row in the database.".to_string(),
        });
    };
    match validate::check_project(&row, id.as_str())
        .into_iter()
        .next()
    {
        None => Ok(row),
        Some(d) => Err(CliError::FileInvalid {
            file: label,
            field: d.field,
            reason: d.reason,
        }),
    }
}

fn parse_workspace(bytes: &[u8], label: &str) -> Result<WorkspaceFile, CliError> {
    parse_file_expected(bytes, label, layout::WORKSPACE_FORMAT_VERSION)
}
