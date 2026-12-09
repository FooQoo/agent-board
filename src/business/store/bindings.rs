//! Folder bindings: the project a local folder works on.
//!
//! The bindings are kept in `agboard.db` (the `bindings` row of `app_documents`), never in the
//! shared files, so one machine's folder paths are not shared. A binding names
//! its project by ID: a rename keeps the binding, and a project created later
//! under the same name is never taken for the old one. A folder belongs to one
//! project; a project may have several folders.
//!
//! A card's git worktree also belongs to the card's project while it exists, but that is not
//! stored here: it follows from the worktree's row in `agboard.db`, which the system layer reads
//! and hands in (`system::worktree::folders`).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::FileStore;
use super::layout::FORMAT_VERSION;
use super::lock::WriteLock;
use super::reader;
use crate::domain::{Changed, ProjectId, ProjectMeta};
use crate::error::CliError;
use crate::foundation::database::{DatabaseError, documents};

/// The name of the project and the first of its bound folders that still exists.
pub fn resolve_project(
    files: &FileStore,
    project: &ProjectId,
) -> Result<(String, PathBuf), CliError> {
    let catalog = files.catalog()?;
    let meta = catalog
        .projects
        .iter()
        .find(|meta| meta.id == *project)
        .ok_or_else(|| CliError::ProjectNotFound {
            project: project.to_string(),
        })?;
    let folder = files
        .bindings()?
        .into_iter()
        .filter(|binding| binding.project_id == *project)
        .map(|binding| binding.folder)
        .find(|folder| folder.is_dir())
        .ok_or_else(|| CliError::ProjectHasNoFolder {
            project: meta.name.clone(),
        })?;
    Ok((meta.name.clone(), folder))
}

/// How the bindings are named in errors: the `bindings` row of `app_documents` in the database.
pub const BINDINGS_FILE: &str = "agboard.db (bindings)";
/// The row of `app_documents` that holds the bindings.
const BINDINGS_ROW: &str = "bindings";
const BINDINGS_LOCK: &str = ".bindings.lock";

/// A folder bound to a project. `folder` is canonical, so it compares equal
/// to the folder a command starts from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub project_id: ProjectId,
    pub folder: PathBuf,
}

/// The project a folder resolves to and the bound folder that decided it.
#[derive(Debug, Clone)]
pub struct ResolvedBinding {
    pub project: ProjectMeta,
    pub bound_root: PathBuf,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BindingsFile {
    format_version: u32,
    bindings: Vec<BindingEntry>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BindingEntry {
    project_id: String,
    folder: PathBuf,
}

/// The folder as an absolute path with no symbolic links, which is how
/// bindings store it. A missing path or a file is refused.
pub fn canonical_folder(path: &Path) -> Result<PathBuf, CliError> {
    let refused = || CliError::InvalidValue {
        field: "--folder".to_string(),
        reason: "Use an existing folder.".to_string(),
    };
    let canonical = fs::canonicalize(path).map_err(|_| refused())?;
    if canonical.is_dir() {
        Ok(canonical)
    } else {
        Err(refused())
    }
}

impl FileStore {
    /// The database beside the shared folder, in the data directory.
    fn bindings_database(&self) -> PathBuf {
        super::layout::database_file(self.shared_dir())
    }

    /// The lock that orders binding changes, in the data directory.
    pub(super) fn bindings_lock_path(&self) -> PathBuf {
        self.bindings_database().with_file_name(BINDINGS_LOCK)
    }

    /// Every binding. A missing row has none. A row that does not follow
    /// the format is an error, never silently taken as empty.
    pub fn bindings(&self) -> Result<Vec<Binding>, CliError> {
        let database = self.bindings_database();
        // A data area without a database has no bindings; reading must not create one.
        if !database.exists() {
            return Ok(Vec::new());
        }
        let Some(text) =
            documents::read(&database, BINDINGS_ROW).map_err(DatabaseError::into_cli)?
        else {
            return Ok(Vec::new());
        };
        let file: BindingsFile =
            serde_json::from_str(&text).map_err(|e| CliError::FileInvalid {
                file: BINDINGS_FILE.to_string(),
                field: String::new(),
                reason: e.to_string(),
            })?;
        if file.format_version != FORMAT_VERSION {
            return Err(CliError::FormatUnsupported {
                file: BINDINGS_FILE.to_string(),
                version: file.format_version.to_string(),
                expected: FORMAT_VERSION,
            });
        }
        file.bindings
            .into_iter()
            .map(|entry| {
                let project_id =
                    entry
                        .project_id
                        .parse::<ProjectId>()
                        .map_err(|_| CliError::FileInvalid {
                            file: BINDINGS_FILE.to_string(),
                            field: entry.project_id.clone(),
                            reason: "The project ID is not valid.".to_string(),
                        })?;
                Ok(Binding {
                    project_id,
                    folder: entry.folder,
                })
            })
            .collect()
    }

    pub(super) fn write_bindings(&self, bindings: &[Binding]) -> Result<(), CliError> {
        let file = BindingsFile {
            format_version: FORMAT_VERSION,
            bindings: bindings
                .iter()
                .map(|b| BindingEntry {
                    project_id: b.project_id.as_str().to_string(),
                    folder: b.folder.clone(),
                })
                .collect(),
        };
        let mut text = serde_json::to_string_pretty(&file).map_err(|e| CliError::FileInvalid {
            file: BINDINGS_FILE.to_string(),
            field: String::new(),
            reason: e.to_string(),
        })?;
        text.push('\n');
        documents::update(&self.bindings_database(), BINDINGS_ROW, |_| {
            Ok::<_, DatabaseError>((Some(text), ()))
        })
        .map_err(DatabaseError::into_cli)
    }

    /// The binding of this folder, if its project still exists. A binding
    /// whose project was deleted no longer holds the folder.
    pub fn live_binding_for_folder(&self, folder: &Path) -> Result<Option<Binding>, CliError> {
        let projects = reader::list_projects(self.shared_dir())?;
        Ok(self
            .bindings()?
            .into_iter()
            .find(|b| b.folder == folder && projects.iter().any(|p| p.id == b.project_id)))
    }

    /// Bind a folder to a project under the bindings lock. Binding a folder to
    /// the project it already belongs to changes nothing. A folder that belongs
    /// to a project which still exists is refused, and nothing is written. A
    /// binding whose project was deleted gives way to the new one.
    pub fn bind_folder(&self, id: &ProjectId, folder: &Path) -> Result<Changed<Binding>, CliError> {
        let _lock = WriteLock::acquire(&self.bindings_lock_path())?;
        let mut bindings = self.bindings()?;
        let projects = reader::list_projects(self.shared_dir())?;
        if let Some(existing) = bindings.iter().find(|b| b.folder == folder).cloned() {
            if existing.project_id == *id {
                return Ok(Changed {
                    value: existing,
                    changed: false,
                });
            }
            if projects.iter().any(|p| p.id == existing.project_id) {
                return Err(CliError::FolderBoundElsewhere {
                    folder: folder.display().to_string(),
                });
            }
            bindings.retain(|b| b.folder != folder);
        }
        let binding = Binding {
            project_id: id.clone(),
            folder: folder.to_path_buf(),
        };
        bindings.push(binding.clone());
        self.write_bindings(&bindings)?;
        Ok(Changed {
            value: binding,
            changed: true,
        })
    }

    /// The nearest of the bindings and of `worktrees` whose folder contains `start`, which must
    /// already be canonical. The project is not looked up here.
    fn nearest_binding(
        &self,
        start: &Path,
        worktrees: &[Binding],
    ) -> Result<Option<Binding>, CliError> {
        Ok(self
            .bindings()?
            .into_iter()
            .chain(worktrees.iter().cloned())
            .filter(|b| start.starts_with(&b.folder))
            .max_by_key(|b| b.folder.components().count()))
    }

    /// The binding that governs `start`: the nearest bound folder that contains
    /// it, with that folder's project. `worktrees` are the cards' worktree folders that exist
    /// now, each with its card's project; they count as bound folders here and nowhere else, so
    /// a worktree is never taken for its project's own folder. Pass them from
    /// `system::worktree::folders`, which reads them from `agboard.db`. `None` means no bound folder
    /// contains `start`. The nearest binding is final: when its project no longer
    /// exists the result is `BoundProjectMissing`, and a binding of a parent
    /// folder is never used instead. A `start` that cannot be resolved is
    /// `FolderUnbound`. Only a match reads the project registry.
    pub fn resolve_binding_among(
        &self,
        start: &Path,
        worktrees: &[Binding],
    ) -> Result<Option<ResolvedBinding>, CliError> {
        let shown = start.display().to_string();
        let Ok(canonical) = fs::canonicalize(start) else {
            return Err(CliError::FolderUnbound { folder: shown });
        };
        let Some(nearest) = self.nearest_binding(&canonical, worktrees)? else {
            return Ok(None);
        };
        reader::list_projects(self.shared_dir())?
            .into_iter()
            .find(|project| project.id == nearest.project_id)
            .map(|project| {
                Some(ResolvedBinding {
                    project,
                    bound_root: nearest.folder,
                })
            })
            .ok_or(CliError::BoundProjectMissing { folder: shown })
    }

    /// The project a folder works on: the binding of the nearest bound folder
    /// that contains `start`, among the bindings and `worktrees` (see
    /// [`resolve_binding_among`](Self::resolve_binding_among)). Nothing is guessed. No binding,
    /// an unreadable folder, or a bound project that no longer exists is an error.
    pub fn project_for_folder_among(
        &self,
        start: &Path,
        worktrees: &[Binding],
    ) -> Result<ProjectMeta, CliError> {
        match self.resolve_binding_among(start, worktrees)? {
            Some(resolved) => Ok(resolved.project),
            None => Err(CliError::FolderUnbound {
                folder: start.display().to_string(),
            }),
        }
    }
}
