//! Reverse-spec scope: what a "current spec" reverse-engineering job would read, shown to the
//! person before any code is read.
//!
//! [`scope`] works from git metadata alone. It resolves a commit, lists the files tracked at it
//! (`git ls-tree`, with no file content fetched), and decides for every tracked file whether it
//! is included or excluded and why ([`rules`]). It reads the project's Docs only for the Feature
//! Catalog ([`catalog`]). It writes nothing. Uncommitted changes in the working tree are counted
//! and reported, but never part of the scope: only the commit is read.
//!
//! [`read`] prints files of the commit that the scope rules include, and [`check`] verifies the
//! evidence references of a draft against the commit. Both read git objects only, never the
//! working tree, and write nothing. [`repo`] holds what the three share.
//!
//! [`save`] is the one writer: it puts a reviewed draft that passes [`check`] in place of the
//! feature's spec file in the Docs, whole or not at all, and only over the revision the review
//! started from.
//!
//! [`diff`] compares a saved spec with a newer commit: which evidence moved, changed, or is gone,
//! and which files of the entries and tests were added or removed.

mod catalog;
mod check;
mod diff;
mod git;
mod model;
mod read;
mod repo;
pub mod rules;
mod save;

pub use self::catalog::{Catalog, CatalogFeature, SPEC_FILE};
pub use self::check::{CheckReport, CheckRequest, ProblemKind, Statement, Status, check};
pub use self::diff::{
    Change, DiffAnswer, DiffRequest, FileChangeKind, Outcome as DiffOutcome, Relation, diff,
};
pub use self::model::*;
pub use self::read::{ReadAnswer, ReadRequest, read};
use self::repo::{Repo, Verdict, short};
pub use self::rules::Exclusion;
pub use self::save::{Base, SaveAnswer, SaveRequest, save};
use crate::business::docs::reader::read_file;
use crate::business::docs::{DocsPath, DocsRoot};
use crate::business::store::FileStore;
use crate::domain::ProjectMeta;
use crate::error::CliError;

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

/// The spec file of a feature, relative to the Docs folder: the catalog feature's `SPEC.md`, or
/// `<ID>/SPEC.md` beside the catalog's features, or `features/<ID>/SPEC.md` without a catalog.
fn destination_of(docs: &catalog::DocsScan, id: &str) -> Result<String, CliError> {
    if let Some(feature) = docs
        .catalog
        .as_ref()
        .and_then(|c| c.features.iter().find(|f| f.id == id))
    {
        return Ok(feature.spec_path.clone());
    }
    if !valid_feature_id(id) {
        return Err(CliError::SpecFeatureInvalid {
            feature: id.to_owned(),
        });
    }
    Ok(match docs.catalog.as_ref().map(|c| c.folder.as_str()) {
        Some("") => format!("{id}/{SPEC_FILE}"),
        Some(folder) => format!("{folder}/{id}/{SPEC_FILE}"),
        None => format!("features/{id}/{SPEC_FILE}"),
    })
}

/// The revision of the spec file now, or `None` when it cannot be read as a Docs file.
fn destination_revision(root: &DocsRoot, path: &str) -> Option<String> {
    let path = DocsPath::parse(path).ok()?;
    read_file(root, &path).ok().map(|file| file.revision)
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
            let path = destination_of(&docs, id)?;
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

    let repo = Repo::open(
        files,
        project,
        request.folder.as_deref(),
        request.commit.as_deref().unwrap_or("HEAD"),
    )?;
    let sha = repo.sha.clone();
    let uncommitted_changes = git::uncommitted_count(&repo.root)?;

    let mut included = Vec::new();
    let mut excluded = Vec::new();
    for (path, verdict) in repo.tree()?.files {
        match verdict {
            Verdict::Included(size) => included.push(IncludedFile { path, size }),
            Verdict::Excluded(reason) => excluded.push(ExcludedFile { path, reason }),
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
        repository_root: repo.root.display().to_string(),
        commit: repo.commit_info(),
        uncommitted_changes,
        destination: Destination {
            exists: docs.has_file(&destination_path),
            revision: destination_revision(&root, &destination_path),
            path: destination_path,
        },
        included,
        excluded,
    })))
}
