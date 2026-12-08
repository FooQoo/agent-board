//! Where each evidence reference of a saved spec stands at the compared commit.

use std::collections::{HashMap, HashSet};

use super::super::check::Reference;
use super::super::git::{self, PathChange};
use super::super::read::split_lines;
use super::super::repo::{Repo, Tree, Verdict, short};
use super::hunks::{self, Hunk};
use super::model::{Change, RefDiff};
use crate::error::CliError;

/// The two commits and what changed between them.
pub(super) struct Compare<'a> {
    /// The repository at the compared commit.
    pub repo: &'a Repo,
    /// The commit the spec was read at.
    pub base: String,
    pub old_tree: Tree,
    pub new_tree: Tree,
    /// Old path to new path, for renamed files.
    renames: HashMap<String, String>,
    deleted: HashSet<String>,
    modified: HashSet<String>,
    hunks: HashMap<String, Vec<Hunk>>,
    new_lines: HashMap<String, Vec<String>>,
}

impl<'a> Compare<'a> {
    pub fn new(
        repo: &'a Repo,
        base: String,
        old_tree: Tree,
        changes: &[PathChange],
    ) -> Result<Self, CliError> {
        let mut compare = Compare {
            new_tree: repo.tree()?,
            repo,
            base,
            old_tree,
            renames: HashMap::new(),
            deleted: HashSet::new(),
            modified: HashSet::new(),
            hunks: HashMap::new(),
            new_lines: HashMap::new(),
        };
        for change in changes {
            match change.status {
                'R' => {
                    compare
                        .renames
                        .insert(change.old.clone(), change.new.clone());
                }
                'D' => {
                    compare.deleted.insert(change.old.clone());
                }
                // A copy leaves its source as it was.
                'C' | 'A' => {}
                _ => {
                    compare.modified.insert(change.old.clone());
                }
            }
        }
        Ok(compare)
    }

    fn hunks_of(&mut self, old: &str, new: &str) -> Result<&[Hunk], CliError> {
        if !self.hunks.contains_key(old) {
            let diff = git::file_diff(&self.repo.root, &self.base, old, &self.repo.sha, new)?;
            self.hunks.insert(old.to_owned(), hunks::parse(&diff));
        }
        Ok(&self.hunks[old])
    }

    fn lines_of(&mut self, path: &str) -> Result<&[String], CliError> {
        if !self.new_lines.contains_key(path) {
            let text = self.repo.blob_text(path)?;
            let lines = split_lines(&text).into_iter().map(str::to_owned).collect();
            self.new_lines.insert(path.to_owned(), lines);
        }
        Ok(&self.new_lines[path])
    }

    /// What happened to the lines one reference points at.
    pub fn reference(&mut self, r: &Reference) -> Result<RefDiff, CliError> {
        let commit = short(&self.repo.sha);
        let result = |change: Change, now: Option<String>, detail: Option<String>| RefDiff {
            text: r.text.clone(),
            change,
            now,
            detail,
        };
        if r.outside_repo || !matches!(self.old_tree.verdict(&r.path), Some(Verdict::Included(_))) {
            let detail = format!(
                "{} was not an included file at the spec's commit {}.",
                r.path,
                short(&self.base)
            );
            return Ok(result(Change::Removed, None, Some(detail)));
        }
        if self.deleted.contains(&r.path) {
            let detail = format!("{} was removed by commit {commit}.", r.path);
            return Ok(result(Change::Removed, None, Some(detail)));
        }
        let new_path = self.renames.get(&r.path).cloned().unwrap_or(r.path.clone());
        match self.new_tree.verdict(&new_path) {
            Some(Verdict::Included(_)) => {}
            Some(Verdict::Excluded(reason)) => {
                let detail = format!(
                    "{new_path} is excluded from the scope at commit {commit} ({}).",
                    reason.as_str()
                );
                return Ok(result(Change::Removed, None, Some(detail)));
            }
            None => {
                let detail = format!("{new_path} is not tracked at commit {commit}.");
                return Ok(result(Change::Removed, None, Some(detail)));
            }
        }
        let renamed = new_path != r.path;
        if !renamed && !self.modified.contains(&r.path) {
            return Ok(result(Change::Same, None, None));
        }
        let path = r.path.clone();
        let mapped = hunks::map(self.hunks_of(&path, &new_path)?, r.start, r.end);
        let now = Some(location(&new_path, mapped.start, mapped.end, r));
        if !mapped.touched {
            if !renamed && mapped.start == r.start {
                return Ok(result(Change::Same, None, None));
            }
            return Ok(result(Change::Moved, now, None));
        }
        if let Some(symbol) = &r.symbol
            && !self.lines_of(&new_path)?.iter().any(|l| l.contains(symbol))
        {
            let detail = format!("\"{symbol}\" no longer occurs in {new_path}.");
            return Ok(result(Change::Removed, None, Some(detail)));
        }
        let detail = format!(
            "lines {}-{} of {} changed; read {} at commit {commit}.",
            r.start,
            r.end,
            r.path,
            now.as_deref().unwrap_or_default()
        );
        Ok(result(Change::Changed, now, Some(detail)))
    }
}

/// A reference in the form a spec writes it, at its new place.
fn location(path: &str, start: usize, end: usize, r: &Reference) -> String {
    let lines = if r.start == r.end && start == end {
        start.to_string()
    } else {
        format!("{start}-{end}")
    };
    match &r.symbol {
        Some(symbol) => format!("{path}:{lines}#{symbol}"),
        None => format!("{path}:{lines}"),
    }
}
