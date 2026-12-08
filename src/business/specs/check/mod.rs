//! `spec check`: verifies the evidence of a reverse-spec draft against one commit.
//!
//! The draft is Markdown whose items (list items and paragraphs) each carry one status tag and
//! point at code or tests with inline references such as `src/a.rs:10-20#symbol`. Every
//! reference is checked against the files tracked at the commit, through the same scope rules as
//! `spec read`. Only the draft and the commit's git objects are read, never the working tree;
//! nothing is written.

mod parse;
mod refs;
mod report;

use std::collections::HashMap;
use std::path::PathBuf;

pub(super) use self::refs::Reference;
pub use self::refs::Status;
use self::refs::analyze;
pub use self::report::*;
use super::read::split_lines;
use super::repo::{Repo, Tree, Verdict, short};
use crate::business::store::FileStore;
use crate::domain::ProjectMeta;
use crate::error::CliError;

/// What `spec check` was asked.
#[derive(Debug, Clone, Default)]
pub struct CheckRequest {
    /// The draft's text.
    pub draft: String,
    /// Where the draft came from, for the report.
    pub label: String,
    pub commit: Option<String>,
    pub folder: Option<PathBuf>,
}

/// The files read so far, split into lines, by path.
struct Evidence<'a> {
    repo: &'a Repo,
    tree: Tree,
    lines: HashMap<String, Vec<String>>,
}

impl Evidence<'_> {
    /// What is wrong with a reference, if anything.
    fn problem(&mut self, r: &Reference) -> Result<Option<(ProblemKind, String)>, CliError> {
        let commit = short(&self.repo.sha);
        if r.outside_repo {
            let detail = format!(
                "{} is not a path inside the repository (give it relative to the root, without ..).",
                r.text
            );
            return Ok(Some((ProblemKind::NotInScope, detail)));
        }
        match self.tree.verdict(&r.path) {
            None => {
                let detail = format!("{} is not tracked at commit {commit}.", r.path);
                return Ok(Some((ProblemKind::NotInScope, detail)));
            }
            Some(Verdict::Excluded(reason)) => {
                let detail = format!(
                    "{} is excluded from the scope ({}).",
                    r.path,
                    reason.as_str()
                );
                return Ok(Some((ProblemKind::NotInScope, detail)));
            }
            Some(Verdict::Included(_)) => {}
        }
        if !self.lines.contains_key(&r.path) {
            let text = self.repo.blob_text(&r.path)?;
            let lines = split_lines(&text).into_iter().map(str::to_owned).collect();
            self.lines.insert(r.path.clone(), lines);
        }
        let lines = &self.lines[&r.path];
        if r.start < 1 || r.start > r.end || r.end > lines.len() {
            let detail = format!(
                "lines {}-{} are outside {}, which has {} lines.",
                r.start,
                r.end,
                r.path,
                lines.len()
            );
            return Ok(Some((ProblemKind::BadLines, detail)));
        }
        if let Some(symbol) = &r.symbol
            && !lines[r.start - 1..r.end].iter().any(|l| l.contains(symbol))
        {
            let detail = format!(
                "\"{symbol}\" does not occur in lines {}-{} of {}.",
                r.start, r.end, r.path
            );
            return Ok(Some((ProblemKind::SymbolNotFound, detail)));
        }
        Ok(None)
    }
}

/// One statement of a spec, read the way `spec check` reads it.
pub(super) struct SpecItem {
    pub line: usize,
    /// The one status tag; `None` when the item has none or several.
    pub status: Option<Status>,
    pub text: String,
    pub references: Vec<Reference>,
}

/// The `source_commit` of a spec and its statements.
pub(super) fn items_of(text: &str) -> Result<(Option<String>, Vec<SpecItem>), CliError> {
    let draft = parse::parse(text)?;
    let items = draft
        .items
        .into_iter()
        .map(|item| {
            let analysis = analyze(&item.text);
            SpecItem {
                line: item.line,
                status: match analysis.statuses.as_slice() {
                    [only] => Some(*only),
                    _ => None,
                },
                text: analysis.text,
                references: analysis.references,
            }
        })
        .collect();
    Ok((draft.source_commit, items))
}

/// The commit to check against, and a note when `--commit` and `source_commit` disagree.
fn open_repo(
    files: &FileStore,
    project: &ProjectMeta,
    request: &CheckRequest,
    source: Option<&str>,
) -> Result<(Repo, Option<String>), CliError> {
    let requested = request
        .commit
        .as_deref()
        .or(source)
        .ok_or_else(|| CliError::SpecDraftInvalid {
            reason: "The draft names no commit. Give --commit, or set source_commit in its front matter.".into(),
        })?;
    let repo = Repo::open(files, project, request.folder.as_deref(), requested)?;
    let (Some(_), Some(source)) = (request.commit.as_deref(), source) else {
        return Ok((repo, None));
    };
    let checked = short(&repo.sha);
    let note = match Repo::resolve(&repo.root, source) {
        Ok(sha) if sha == repo.sha => None,
        Ok(sha) => Some(format!(
            "source_commit {source} is commit {}, not the {checked} given with --commit; checked against {checked}.",
            short(&sha)
        )),
        Err(CliError::SpecCommitNotFound { .. }) => Some(format!(
            "source_commit {source} is not a commit of the repository; checked against {checked} from --commit."
        )),
        Err(other) => return Err(other),
    };
    Ok((repo, note))
}

pub fn check(
    files: &FileStore,
    project: &ProjectMeta,
    request: &CheckRequest,
) -> Result<CheckReport, CliError> {
    let draft = parse::parse(&request.draft)?;
    let (repo, note) = open_repo(files, project, request, draft.source_commit.as_deref())?;
    let mut evidence = Evidence {
        tree: repo.tree()?,
        repo: &repo,
        lines: HashMap::new(),
    };
    let mut counts = Counts::default();
    let mut statements = Vec::new();
    let mut problems = Vec::new();
    if let Some(line) = draft.unclosed_comment {
        problems.push(Problem {
            line,
            kind: ProblemKind::UnclosedComment,
            detail: "The HTML comment opened here is never closed with -->, so the rest of the draft is not checked.".into(),
        });
    }
    for item in draft.items {
        let analysis = analyze(&item.text);
        let mut problem = |kind: ProblemKind, detail: String| {
            problems.push(Problem {
                line: item.line,
                kind,
                detail,
            });
        };
        let status = match analysis.statuses.as_slice() {
            [] => {
                problem(
                    ProblemKind::Unmarked,
                    "The item has no status tag, such as [confirmed] or [unverified].".into(),
                );
                None
            }
            [only] => {
                counts.count(*only);
                if only.needs_evidence() && analysis.references.is_empty() {
                    problem(
                        ProblemKind::NoEvidence,
                        "The item is not [unverified] but has no reference such as `src/a.rs:10-20`."
                            .into(),
                    );
                }
                Some(*only)
            }
            many => {
                let tags: Vec<&str> = many.iter().map(|s| s.id()).collect();
                problem(
                    ProblemKind::SeveralStatuses,
                    format!(
                        "The item has {} status tags ({}); keep one.",
                        many.len(),
                        tags.join(", ")
                    ),
                );
                None
            }
        };
        let mut reports = Vec::new();
        for r in &analysis.references {
            counts.references += 1;
            let found = evidence.problem(r)?;
            if let Some((kind, detail)) = &found {
                counts.broken_references += 1;
                problem(*kind, detail.clone());
            }
            reports.push(RefReport {
                text: r.text.clone(),
                path: r.path.clone(),
                start: r.start,
                end: r.end,
                symbol: r.symbol.clone(),
                problem: found.map(|(kind, _)| kind),
            });
        }
        statements.push(Statement {
            line: item.line,
            status,
            text: analysis.text,
            references: reports,
        });
    }
    counts.statements = statements.len();
    Ok(CheckReport {
        ok: problems.is_empty(),
        draft: request.label.clone(),
        commit: CheckCommit {
            sha: repo.sha.clone(),
            short_sha: short(&repo.sha),
        },
        note,
        counts,
        statements,
        problems,
    })
}
