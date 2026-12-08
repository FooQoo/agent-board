//! `spec diff`: compare the saved spec of a feature, read at its `source_commit`, with a newer
//! commit of the code.
//!
//! Every evidence reference of the spec is followed through `git diff` from the spec's commit
//! to the compared one: its lines are the same, moved (same content, other lines or another
//! file name), changed (a line of the range differs: the behavior may differ), or removed (the
//! file or the symbol is gone, or the file left the scope). A statement takes the worst of its
//! references. Files added, removed, or renamed under the feature's entries, and tests added or
//! removed beside the tests the spec cites, are listed as candidates too. When nothing differs
//! the answer says so, and no new spec is needed.
//!
//! Only git objects and the spec file are read. The one write is the optional new draft
//! (`--write-draft`), a new file outside the Docs; the spec itself is changed only by
//! `spec save`, after the user's review.

mod compare;
mod draft;
mod files;
mod hunks;
mod model;

use std::collections::{BTreeSet, HashMap};

use serde_yaml_ng::Value;

use self::compare::Compare;
pub use self::model::*;
use super::check::{CheckCommit, items_of};
use super::repo::{Repo, short};
use super::{catalog, destination_of, git};
use crate::business::docs::reader::read_file;
use crate::business::docs::{DocsPath, DocsRoot};
use crate::business::store::FileStore;
use crate::business::store::frontmatter::{self, Split};
use crate::domain::ProjectMeta;
use crate::error::CliError;

fn commit_of(sha: &str) -> CheckCommit {
    CheckCommit {
        sha: sha.to_owned(),
        short_sha: short(sha),
    }
}

/// The `code_refs` of the spec's front matter, as repository paths without a trailing `/`.
fn entries_of(spec: &str) -> Vec<String> {
    let text = spec.replace("\r\n", "\n");
    let Split::Found { yaml, .. } = frontmatter::split(&text) else {
        return Vec::new();
    };
    let Ok(front) = frontmatter::read_yaml(yaml) else {
        return Vec::new();
    };
    front
        .get("code_refs")
        .and_then(Value::as_sequence)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().trim_start_matches("./").trim_end_matches('/'))
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

pub fn diff(
    files: &FileStore,
    project: &ProjectMeta,
    request: &DiffRequest,
) -> Result<DiffAnswer, CliError> {
    let feature = request.feature.trim().to_owned();
    let root = DocsRoot::of_project(files.shared_dir(), &project.id);
    let docs = catalog::scan(&root)?;
    let spec_path = destination_of(&docs, &feature)?;
    let repo = Repo::open(
        files,
        project,
        request.folder.as_deref(),
        request.commit.as_deref().unwrap_or("HEAD"),
    )?;
    let mut answer = DiffAnswer {
        feature,
        spec_path: spec_path.clone(),
        spec_revision: None,
        outcome: Outcome::NoBaseline,
        reason: None,
        base: None,
        commit: commit_of(&repo.sha),
        counts: DiffCounts::default(),
        statements: Vec::new(),
        files: Vec::new(),
        draft: None,
    };
    let spec = match read_file(&root, &DocsPath::parse(&spec_path)?) {
        Ok(file) => file,
        Err(CliError::DocsNotFound { .. }) => {
            answer.reason = Some(format!("{spec_path} does not exist in the Docs."));
            return Ok(answer);
        }
        Err(other) => return Err(other),
    };
    answer.spec_revision = Some(spec.revision.clone());
    let (source, items) = items_of(&spec.content)?;
    let Some(source) = source else {
        answer.reason = Some(format!(
            "{spec_path} has no source_commit in its front matter."
        ));
        return Ok(answer);
    };
    let base = match Repo::resolve(&repo.root, &source) {
        Ok(sha) => sha,
        Err(CliError::SpecCommitNotFound { .. }) => {
            answer.reason = Some(format!(
                "source_commit {source} is not a commit of the repository."
            ));
            return Ok(answer);
        }
        Err(other) => return Err(other),
    };
    answer.base = Some(commit_of(&base));

    let base_repo = Repo {
        root: repo.root.clone(),
        sha: base.clone(),
        requested: source,
    };
    let changes = git::changed_paths(&repo.root, &base, &repo.sha)?;
    let mut compare = Compare::new(&repo, base, base_repo.tree()?, &changes)?;
    let mut cited = BTreeSet::new();
    let mut moved = HashMap::new();
    for item in &items {
        let mut references = Vec::new();
        for r in &item.references {
            cited.insert(r.path.clone());
            let found = compare.reference(r)?;
            if let (Change::Moved, Some(now)) = (found.change, &found.now) {
                moved.insert(found.text.clone(), now.clone());
            }
            references.push(found);
        }
        let change = references
            .iter()
            .map(|r| r.change)
            .max()
            .unwrap_or(Change::Same);
        let counts = &mut answer.counts;
        counts.statements += 1;
        match change {
            Change::Same => counts.same += 1,
            Change::Moved => counts.moved += 1,
            Change::Changed => counts.changed += 1,
            Change::Removed => counts.removed += 1,
        }
        if change != Change::Same {
            answer.statements.push(StatementDiff {
                line: item.line,
                status: item.status,
                text: item.text.clone(),
                change,
                references,
            });
        }
    }
    let entries = entries_of(&spec.content);
    answer.files = files::related(
        &changes,
        &entries,
        &cited,
        &compare.old_tree,
        &compare.new_tree,
    );
    answer.counts.files = answer.files.len();
    let c = &answer.counts;
    answer.outcome = if c.changed + c.removed + c.files > 0 {
        Outcome::Changed
    } else if c.moved > 0 {
        Outcome::Moved
    } else {
        Outcome::Same
    };

    if let Some(path) = &request.write_draft
        && answer.outcome != Outcome::Same
    {
        let text = draft::rewrite(&spec.content, &repo.sha, &moved);
        draft::write_new(path, root.dir(), &text)?;
        answer.draft = Some(path.display().to_string());
    }
    Ok(answer)
}
