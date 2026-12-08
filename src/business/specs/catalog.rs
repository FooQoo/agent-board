//! The Feature Catalog of a project's Docs: the features a reverse-spec job can name.
//!
//! A catalog is a Markdown or MDX file whose front matter says `kind: feature_catalog`. Its
//! features are the sibling folders of the catalog that hold a `SPEC.md` whose front matter says
//! `kind: feature`. The Docs are data: only the front matter is read, and nothing in it is run.

use std::collections::BTreeSet;

use serde::Serialize;
use serde_yaml_ng::Value;

use crate::business::docs::reader::{read_file, read_tree};
use crate::business::docs::{DocsPath, DocsRoot, DocsTreeNode, NodeKind};
use crate::business::store::frontmatter::{self, Split};
use crate::error::CliError;

/// The file name of a feature's spec.
pub const SPEC_FILE: &str = "SPEC.md";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogFeature {
    pub id: String,
    pub title: String,
    pub summary: String,
    /// The spec file, relative to the Docs folder.
    pub spec_path: String,
    pub code_refs: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Catalog {
    /// The catalog file, relative to the Docs folder.
    pub path: String,
    /// The folder of the catalog, relative to the Docs folder; empty at the root.
    pub folder: String,
    pub features: Vec<CatalogFeature>,
}

/// What the Docs hold that matters to a scope.
pub struct DocsScan {
    pub catalog: Option<Catalog>,
    /// Every file of the Docs, relative to the Docs folder.
    files: BTreeSet<String>,
}

impl DocsScan {
    pub fn has_file(&self, path: &str) -> bool {
        self.files.contains(path)
    }
}

fn collect(nodes: &[DocsTreeNode], files: &mut BTreeSet<String>, markdown: &mut Vec<String>) {
    for node in nodes {
        match node.kind {
            NodeKind::File => {
                files.insert(node.path.clone());
                if node.name.ends_with(".md") || node.name.ends_with(".mdx") {
                    markdown.push(node.path.clone());
                }
            }
            NodeKind::Dir => collect(node.children.as_deref().unwrap_or(&[]), files, markdown),
        }
    }
}

/// The front matter of a Docs file as a YAML value, when the file has a readable one.
fn front_matter(root: &DocsRoot, path: &str) -> Option<Value> {
    let path = DocsPath::parse(path).ok()?;
    let file = read_file(root, &path).ok()?;
    let text = file.content.replace("\r\n", "\n");
    match frontmatter::split(&text) {
        Split::Found { yaml, .. } => frontmatter::read_yaml(yaml).ok(),
        _ => None,
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(|s| s.trim().to_owned())
}

fn is_kind(value: &Value, kind: &str) -> bool {
    value.get("kind").and_then(Value::as_str) == Some(kind)
}

fn depth(path: &str) -> usize {
    path.matches('/').count()
}

/// Scan the Docs: the catalog (the shallowest one, ties by path) and the file list.
pub fn scan(root: &DocsRoot) -> Result<DocsScan, CliError> {
    let tree = read_tree(root)?;
    let mut files = BTreeSet::new();
    let mut markdown = Vec::new();
    collect(&tree.nodes, &mut files, &mut markdown);
    markdown.sort_by(|a, b| depth(a).cmp(&depth(b)).then_with(|| a.cmp(b)));
    let catalog = markdown.iter().find_map(|path| {
        let front = front_matter(root, path)?;
        is_kind(&front, "feature_catalog").then(|| path.clone())
    });
    let catalog = catalog.map(|path| {
        let folder = path.rsplit_once('/').map_or("", |(dir, _)| dir).to_owned();
        let features = features_of(root, &files, &folder);
        Catalog {
            path,
            folder,
            features,
        }
    });
    Ok(DocsScan { catalog, files })
}

fn features_of(root: &DocsRoot, files: &BTreeSet<String>, folder: &str) -> Vec<CatalogFeature> {
    let prefix = if folder.is_empty() {
        String::new()
    } else {
        format!("{folder}/")
    };
    let mut features = Vec::new();
    for path in files {
        let Some(rest) = path.strip_prefix(&prefix) else {
            continue;
        };
        let Some((dir, file)) = rest.split_once('/') else {
            continue;
        };
        if file != SPEC_FILE {
            continue;
        }
        let Some(front) = front_matter(root, path) else {
            continue;
        };
        if !is_kind(&front, "feature") {
            continue;
        }
        let Some(id) = text(&front, "id").filter(|id| !id.is_empty()) else {
            continue;
        };
        let code_refs = front
            .get("code_refs")
            .and_then(Value::as_sequence)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(|s| s.trim().to_owned()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        features.push(CatalogFeature {
            title: text(&front, "title").unwrap_or_else(|| dir.to_owned()),
            summary: text(&front, "summary").unwrap_or_default(),
            id,
            spec_path: path.clone(),
            code_refs,
        });
    }
    features.sort_by(|a, b| a.id.cmp(&b.id));
    features
}
