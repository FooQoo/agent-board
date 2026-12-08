//! `spec save`: put a reviewed current-spec draft in the project's Docs as the feature's
//! `SPEC.md`.
//!
//! The draft must be a feature spec of the named feature (`kind: feature`, the same `id`) and
//! pass [`check`](super::check) with no problem. The destination is the feature's spec file
//! ([`destination_of`](super::destination_of)). The save replaces it only when it is still the
//! revision the review started from (`Base`), and creates it only when it still does not exist,
//! so a newer edit or another save is never lost. The bytes go to a hidden temporary file in the
//! same folder first and are moved into place in one step, so the Docs show the old file or the
//! new one, never a part of either. The project's write lock keeps two saves apart.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_yaml_ng::Value;

use super::check::{CheckCommit, CheckRequest, Counts, check};
use super::{catalog, destination_of};
use crate::business::docs::reader::read_file;
use crate::business::docs::{DocsPath, DocsRoot, revision_of};
use crate::business::store::frontmatter::{self, Split};
use crate::business::store::ops::lock_project;
use crate::business::store::{FileStore, io};
use crate::domain::ProjectMeta;
use crate::error::CliError;

/// What the spec file must still be for the save to go ahead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Base {
    /// The file must not exist: the save creates it.
    New,
    /// The file must still have this revision: the save replaces it.
    Revision(String),
}

impl Base {
    /// `new`, or a revision as `spec scope` reports it (`sha256:` and 64 lower-case hex digits).
    pub fn parse(raw: &str) -> Result<Base, CliError> {
        let raw = raw.trim();
        if raw == "new" {
            return Ok(Base::New);
        }
        if let Some(hex) = raw.strip_prefix("sha256:")
            && hex.len() == 64
            && hex.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
        {
            return Ok(Base::Revision(raw.to_owned()));
        }
        Err(CliError::InvalidValue {
            field: "base".into(),
            reason: format!(
                "\"{raw}\": give new, or the destination revision that spec scope --json reports."
            ),
        })
    }
}

/// What `spec save` was asked.
#[derive(Debug, Clone)]
pub struct SaveRequest {
    /// The draft's text.
    pub draft: String,
    /// Where the draft came from, for messages.
    pub label: String,
    pub feature: String,
    pub base: Base,
    pub commit: Option<String>,
    pub folder: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAnswer {
    pub feature: String,
    /// The spec file, relative to the Docs folder.
    pub path: String,
    /// True when an existing file was replaced, false when a new one was created.
    pub replaced: bool,
    /// The revision of the saved file.
    pub revision: String,
    pub commit: CheckCommit,
    pub counts: Counts,
}

fn invalid(reason: String) -> CliError {
    CliError::SpecDraftInvalid { reason }
}

/// The draft is a feature spec of `feature`, so the Feature Catalog keeps listing it.
fn check_front_matter(request: &SaveRequest) -> Result<(), CliError> {
    let label = &request.label;
    let yaml = match frontmatter::split(&request.draft) {
        Split::Found { yaml, .. } => yaml,
        _ => {
            return Err(invalid(format!(
                "The draft {label} has no front matter. Start it with the front matter of a feature SPEC.md (id, kind: feature, title, ...)."
            )));
        }
    };
    let front = frontmatter::read_yaml(yaml).map_err(|_| {
        invalid(format!(
            "The front matter of the draft {label} is not valid YAML."
        ))
    })?;
    let field = |key: &str| front.get(key).and_then(Value::as_str).map(str::trim);
    if field("kind") != Some("feature") {
        return Err(invalid(format!(
            "The draft {label} needs kind: feature in its front matter, so the Feature Catalog keeps listing it."
        )));
    }
    if field("id") != Some(request.feature.as_str()) {
        return Err(invalid(format!(
            "The draft {label} needs id: {} in its front matter, the feature it is saved as.",
            request.feature
        )));
    }
    Ok(())
}

fn conflict(path: &str, detail: String) -> CliError {
    CliError::SpecSaveConflict {
        path: path.to_owned(),
        detail,
    }
}

/// The folder of the spec file. An existing element that is a link or a file is refused, so the
/// save never writes outside the Docs folder. With `make`, missing folders are made; without
/// it, the walk stops at the first missing one.
fn prepare_folder(root: &DocsRoot, path: &DocsPath, make: bool) -> Result<PathBuf, CliError> {
    let label = path.as_string();
    let mut dir = root.dir().to_path_buf();
    if make {
        fs::create_dir_all(&dir).map_err(|e| io::write_error(&label, e))?;
    }
    let elements = path.elements();
    for element in &elements[..elements.len() - 1] {
        dir.push(element);
        match fs::symlink_metadata(&dir) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(conflict(
                    &label,
                    format!("{element} is a link; links inside the Docs folder are not followed."),
                ));
            }
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => {
                return Err(conflict(
                    &label,
                    format!("{element} is a file, not a folder."),
                ));
            }
            Err(error) if error.kind() == ErrorKind::NotFound && !make => break,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                fs::create_dir(&dir).map_err(|e| io::write_error(&label, e))?;
            }
            Err(error) => return Err(io::write_error(&label, error)),
        }
    }
    Ok(dir)
}

/// The revision of the spec file now, `None` when it does not exist.
fn current_revision(root: &DocsRoot, path: &DocsPath) -> Result<Option<String>, CliError> {
    match read_file(root, path) {
        Ok(file) => Ok(Some(file.revision)),
        Err(CliError::DocsNotFound { .. }) => Ok(None),
        Err(other) => Err(other),
    }
}

/// Write `bytes` to a hidden file in `dir` and move it to `name`: by a hard link when the file
/// must be new (which fails when it appeared meanwhile), else by a rename over it. `Ok(false)`
/// says a new file was wanted and one already exists.
fn put_whole(
    dir: &Path,
    name: &str,
    bytes: &[u8],
    create: bool,
    label: &str,
) -> Result<bool, CliError> {
    let temp = dir.join(format!(
        ".{name}.save-{}",
        io::random_hex(8).map_err(|e| io::write_error(label, e))?
    ));
    let target = dir.join(name);
    let result = (|| -> std::io::Result<bool> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        if create {
            match fs::hard_link(&temp, &target) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::AlreadyExists => return Ok(false),
                Err(error) => return Err(error),
            }
        } else {
            fs::rename(&temp, &target)?;
        }
        // The file is in place; a failed folder sync must not report the save as failed.
        let _ = io::sync_dir(dir);
        Ok(true)
    })();
    let _ = fs::remove_file(&temp);
    result.map_err(|e| io::write_error(label, e))
}

pub fn save(
    files: &FileStore,
    project: &ProjectMeta,
    request: &SaveRequest,
) -> Result<SaveAnswer, CliError> {
    check_front_matter(request)?;
    let report = check(
        files,
        project,
        &CheckRequest {
            draft: request.draft.clone(),
            label: request.label.clone(),
            commit: request.commit.clone(),
            folder: request.folder.clone(),
        },
    )?;
    if !report.ok {
        return Err(CliError::SpecDraftUnchecked {
            draft: request.label.clone(),
            problems: report.problems.len(),
        });
    }

    let shared = files.shared_dir();
    let root = DocsRoot::of_project(shared, &project.id);
    let (_project_dir, _lock) = lock_project(shared, &project.id)?;
    let docs = catalog::scan(&root)?;
    let path_text = destination_of(&docs, &request.feature)?;
    let path = DocsPath::parse(&path_text)?;
    let name = path.elements().last().cloned().unwrap_or_default();
    // Check and compare first, so a refused save makes no folder.
    prepare_folder(&root, &path, false)?;
    let current = current_revision(&root, &path)?;
    let create = match (&request.base, &current) {
        (Base::New, None) => true,
        (Base::Revision(base), Some(now)) if base == now => false,
        (Base::New, Some(_)) => {
            return Err(conflict(
                &path_text,
                "The spec file was created after the review started.".into(),
            ));
        }
        (Base::Revision(_), None) => {
            return Err(conflict(
                &path_text,
                "The spec file was removed after the review started.".into(),
            ));
        }
        (Base::Revision(_), Some(_)) => {
            return Err(conflict(
                &path_text,
                "The spec file was changed after the review started.".into(),
            ));
        }
    };
    let dir = prepare_folder(&root, &path, true)?;
    let bytes = request.draft.as_bytes();
    if !put_whole(&dir, &name, bytes, create, &path_text)? {
        return Err(conflict(
            &path_text,
            "The spec file was created after the review started.".into(),
        ));
    }
    Ok(SaveAnswer {
        feature: request.feature.clone(),
        path: path_text,
        replaced: !create,
        revision: revision_of(bytes),
        commit: report.commit,
        counts: report.counts,
    })
}
