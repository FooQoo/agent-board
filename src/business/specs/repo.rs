//! The repository a spec command reads: the bound folder, its git top level, the commit, and
//! the files tracked at that commit with the decision to include or exclude each.
//!
//! Everything comes from git objects at the commit. The working tree is never read.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::git;
use super::model::CommitInfo;
use super::rules::{self, Exclusion};
use crate::business::store::FileStore;
use crate::domain::ProjectMeta;
use crate::error::CliError;

/// The first seven characters of a commit id.
pub(super) fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}

fn bound_folder(
    files: &FileStore,
    project: &ProjectMeta,
    asked: Option<&Path>,
) -> Result<PathBuf, CliError> {
    let Some(asked) = asked else {
        return crate::business::store::bindings::resolve_project(files, &project.id)
            .map(|(_, folder)| folder);
    };
    let not_bound = || CliError::SpecFolderNotBound {
        folder: asked.display().to_string(),
        project: project.name.clone(),
    };
    let canonical = asked.canonicalize().map_err(|_| not_bound())?;
    files
        .bindings()?
        .into_iter()
        .any(|b| b.project_id == project.id && b.folder == canonical)
        .then_some(canonical)
        .ok_or_else(not_bound)
}

/// A repository and the one commit of it that is read.
pub(super) struct Repo {
    pub root: PathBuf,
    pub sha: String,
    /// The text the person gave, or `HEAD`.
    pub requested: String,
}

impl Repo {
    /// The bound folder (or the one asked for), its repository, and the commit `requested`.
    pub fn open(
        files: &FileStore,
        project: &ProjectMeta,
        folder: Option<&Path>,
        requested: &str,
    ) -> Result<Repo, CliError> {
        let folder = bound_folder(files, project, folder)?;
        let root = match git::toplevel(&folder) {
            Ok(top) if !top.is_empty() => PathBuf::from(top),
            Ok(_) | Err(git::GitFailure::Refused(_)) => {
                return Err(CliError::SpecNotARepository {
                    folder: folder.display().to_string(),
                });
            }
            Err(broken) => return Err(broken.into()),
        };
        let sha = Self::resolve(&root, requested)?;
        Ok(Repo {
            root,
            sha,
            requested: requested.to_owned(),
        })
    }

    /// The full id of the commit `rev` names in this repository.
    pub fn resolve(root: &Path, rev: &str) -> Result<String, CliError> {
        git::resolve_commit(root, rev)?.ok_or_else(|| CliError::SpecCommitNotFound {
            commit: rev.to_owned(),
        })
    }

    pub fn commit_info(&self) -> CommitInfo {
        CommitInfo {
            short_sha: short(&self.sha),
            sha: self.sha.clone(),
            requested: self.requested.clone(),
        }
    }

    pub fn tree(&self) -> Result<Tree, CliError> {
        let mut files = BTreeMap::new();
        for entry in git::list_tree(&self.root, &self.sha)? {
            let verdict = match rules::exclusion(&entry.mode, &entry.kind, &entry.path, entry.size)
            {
                None => Verdict::Included(entry.size),
                Some(reason) => Verdict::Excluded(reason),
            };
            files.insert(entry.path, verdict);
        }
        Ok(Tree { files })
    }

    /// The content of a tracked file at the commit, decoded as UTF-8 with replacement
    /// characters, never read from the working tree.
    pub fn blob_text(&self, path: &str) -> Result<String, CliError> {
        let bytes = git::blob(&self.root, &self.sha, path)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// Whether a scope includes a tracked file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Verdict {
    Included(u64),
    Excluded(Exclusion),
}

/// Every file tracked at the commit, by path.
pub(super) struct Tree {
    pub files: BTreeMap<String, Verdict>,
}

impl Tree {
    pub fn verdict(&self, path: &str) -> Option<Verdict> {
        self.files.get(path).copied()
    }

    /// The files under the folder `folder` (not the folder itself), in path order.
    pub fn under<'a>(
        &'a self,
        folder: &str,
    ) -> impl Iterator<Item = (&'a String, &'a Verdict)> + use<'a> {
        let prefix = format!("{folder}/");
        self.files
            .range(prefix.clone()..)
            .take_while(move |(path, _)| path.starts_with(&prefix))
    }
}
