//! Current-spec scope: what a "current spec" reverse-engineering job would read, shown to the
//! person before any code is read.
//!
//! [`scope`] works from git metadata alone. It resolves a commit, lists the files tracked at it
//! (`git ls-tree`, with no file content fetched), and decides for every tracked file whether it
//! is included or excluded and why ([`rules`]). It reads the project's Docs only for the Feature
//! Catalog ([`catalog`]). It writes nothing. Uncommitted changes in the working tree are counted
//! and reported, but never part of the scope: only the commit is read.

mod catalog;
mod git;
pub mod rules;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

pub use self::catalog::{Catalog, CatalogFeature, SPEC_FILE};
pub use self::rules::Exclusion;
use crate::business::docs::DocsRoot;
use crate::business::store::FileStore;
use crate::domain::ProjectMeta;
use crate::error::CliError;

/// What `spec scope` was asked.
#[derive(Debug, Clone, Default)]
pub struct ScopeRequest {
    pub feature: Option<String>,
    pub title: Option<String>,
    pub entries: Vec<String>,
    pub commit: Option<String>,
    pub folder: Option<PathBuf>,
}

/// The answer: the catalog's features, or the scope of one feature.
pub enum ScopeAnswer {
    Features(FeatureList),
    Scope(Box<SpecScope>),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureList {
    pub project: String,
    /// The catalog file, relative to the Docs folder; absent when the Docs have none.
    pub catalog: Option<String>,
    pub features: Vec<CatalogFeature>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Catalog,
    Manual,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureInfo {
    pub id: String,
    pub title: String,
    pub source: Source,
    pub summary: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryInfo {
    pub path: String,
    /// How many included files the entry covers.
    pub included_files: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryWarning {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitInfo {
    pub sha: String,
    pub short_sha: String,
    /// The text the person gave, or `HEAD`.
    pub requested: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    /// The spec file, relative to the Docs folder.
    pub path: String,
    pub exists: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IncludedFile {
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcludedFile {
    pub path: String,
    pub reason: Exclusion,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecScope {
    pub project: String,
    pub feature: FeatureInfo,
    pub catalog: Option<String>,
    pub entries: Vec<EntryInfo>,
    pub warnings: Vec<EntryWarning>,
    pub repository_root: String,
    pub commit: CommitInfo,
    /// Paths changed or untracked in the working tree. They are not part of the scope.
    pub uncommitted_changes: usize,
    pub destination: Destination,
    pub included: Vec<IncludedFile>,
    pub excluded: Vec<ExcludedFile>,
}

impl SpecScope {
    /// How many files each exclusion reason left out, for the reasons that left out any.
    pub fn excluded_counts(&self) -> BTreeMap<Exclusion, usize> {
        let mut counts = BTreeMap::new();
        for file in &self.excluded {
            *counts.entry(file.reason).or_insert(0) += 1;
        }
        counts
    }
}

fn valid_feature_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// A repository-relative path with `/` separators, with no `.` or `..` element.
fn normalize_entry(raw: &str) -> Result<String, CliError> {
    let invalid = |reason: &str| CliError::InvalidValue {
        field: "entry".into(),
        reason: format!("\"{raw}\": {reason}"),
    };
    if raw.contains('\\') || raw.chars().any(char::is_control) {
        return Err(invalid("use / and no control characters."));
    }
    if raw.starts_with('/') {
        return Err(invalid("give a path relative to the repository root."));
    }
    let parts: Vec<&str> = raw
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    if parts.is_empty() || parts.contains(&"..") {
        return Err(invalid(
            "give a file or folder inside the repository, not the repository itself or a path with ..",
        ));
    }
    Ok(parts.join("/"))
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

/// The feature list when no feature is named, else the scope of the named feature.
pub fn scope(
    files: &FileStore,
    project: &ProjectMeta,
    request: &ScopeRequest,
) -> Result<ScopeAnswer, CliError> {
    let root = DocsRoot::of_project(files.shared_dir(), &project.id);
    let docs = catalog::scan(&root)?;
    let Some(id) = request.feature.as_deref() else {
        return Ok(ScopeAnswer::Features(FeatureList {
            project: project.name.clone(),
            catalog: docs.catalog.as_ref().map(|c| c.path.clone()),
            features: docs.catalog.map(|c| c.features).unwrap_or_default(),
        }));
    };

    let id = id.trim();
    let in_catalog = docs
        .catalog
        .as_ref()
        .and_then(|c| c.features.iter().find(|f| f.id == id));
    let (info, wanted, destination_path) = match in_catalog {
        Some(feature) => {
            let wanted = if request.entries.is_empty() {
                feature.code_refs.clone()
            } else {
                request.entries.clone()
            };
            (
                FeatureInfo {
                    id: feature.id.clone(),
                    title: request
                        .title
                        .clone()
                        .unwrap_or_else(|| feature.title.clone()),
                    source: Source::Catalog,
                    summary: Some(feature.summary.clone()).filter(|s| !s.is_empty()),
                },
                wanted,
                feature.spec_path.clone(),
            )
        }
        None => {
            if !valid_feature_id(id) {
                return Err(CliError::SpecFeatureInvalid {
                    feature: id.to_owned(),
                });
            }
            let folder = docs.catalog.as_ref().map(|c| c.folder.as_str());
            let path = match folder {
                Some("") => format!("{id}/{SPEC_FILE}"),
                Some(folder) => format!("{folder}/{id}/{SPEC_FILE}"),
                None => format!("features/{id}/{SPEC_FILE}"),
            };
            (
                FeatureInfo {
                    id: id.to_owned(),
                    title: request.title.clone().unwrap_or_else(|| id.to_owned()),
                    source: Source::Manual,
                    summary: None,
                },
                request.entries.clone(),
                path,
            )
        }
    };
    if wanted.is_empty() {
        return Err(CliError::SpecEntryRequired {
            feature: info.id.clone(),
        });
    }
    let wanted = wanted
        .iter()
        .map(|entry| normalize_entry(entry))
        .collect::<Result<Vec<_>, _>>()?;

    let folder = bound_folder(files, project, request.folder.as_deref())?;
    let repository_root = match git::toplevel(&folder) {
        Ok(top) if !top.is_empty() => PathBuf::from(top),
        Ok(_) | Err(git::GitFailure::Refused(_)) => {
            return Err(CliError::SpecNotARepository {
                folder: folder.display().to_string(),
            });
        }
        Err(broken) => return Err(broken.into()),
    };
    let requested = request.commit.clone().unwrap_or_else(|| "HEAD".into());
    let sha = git::resolve_commit(&repository_root, &requested)?.ok_or_else(|| {
        CliError::SpecCommitNotFound {
            commit: requested.clone(),
        }
    })?;
    let uncommitted_changes = git::uncommitted_count(&repository_root)?;

    let mut included = Vec::new();
    let mut excluded = Vec::new();
    for entry in git::list_tree(&repository_root, &sha)? {
        match rules::exclusion(&entry.mode, &entry.kind, &entry.path, entry.size) {
            None => included.push(IncludedFile {
                path: entry.path,
                size: entry.size,
            }),
            Some(reason) => excluded.push(ExcludedFile {
                path: entry.path,
                reason,
            }),
        }
    }

    let covers = |entry: &str, path: &str| {
        path == entry || path.strip_prefix(entry).is_some_and(|r| r.starts_with('/'))
    };
    let mut entries = Vec::new();
    let mut warnings = Vec::new();
    for entry in &wanted {
        if entries.iter().any(|e: &EntryInfo| e.path == *entry)
            || warnings.iter().any(|w: &EntryWarning| w.path == *entry)
        {
            continue;
        }
        let count = included.iter().filter(|f| covers(entry, &f.path)).count();
        if count > 0 {
            entries.push(EntryInfo {
                path: entry.clone(),
                included_files: count,
            });
            continue;
        }
        let reasons: Vec<&str> = Exclusion::ALL
            .iter()
            .filter(|reason| {
                excluded
                    .iter()
                    .any(|f| f.reason == **reason && covers(entry, &f.path))
            })
            .map(|reason| reason.as_str())
            .collect();
        let reason = if reasons.is_empty() {
            format!("not found at commit {}", short(&sha))
        } else {
            format!("only excluded files ({})", reasons.join(", "))
        };
        warnings.push(EntryWarning {
            path: entry.clone(),
            reason,
        });
    }
    let strict = info.source == Source::Manual;
    if entries.is_empty() || (strict && !warnings.is_empty()) {
        return Err(CliError::SpecEntryNotFound {
            commit: short(&sha),
            entries: warnings
                .iter()
                .map(|w| format!("{} ({})", w.path, w.reason))
                .collect(),
        });
    }

    Ok(ScopeAnswer::Scope(Box::new(SpecScope {
        project: project.name.clone(),
        feature: info,
        catalog: docs.catalog.as_ref().map(|c| c.path.clone()),
        entries,
        warnings,
        repository_root: repository_root.display().to_string(),
        commit: CommitInfo {
            short_sha: short(&sha),
            sha,
            requested,
        },
        uncommitted_changes,
        destination: Destination {
            exists: docs.has_file(&destination_path),
            path: destination_path,
        },
        included,
        excluded,
    })))
}

fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}
