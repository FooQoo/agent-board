//! The types `spec scope` answers with.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Serialize;

use super::catalog::CatalogFeature;
use super::rules::Exclusion;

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
    /// The revision of the spec file now (the SHA-256 of its bytes), or null when it does not
    /// exist. `spec save --base` takes it, so a save never replaces a newer edit.
    pub revision: Option<String>,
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
