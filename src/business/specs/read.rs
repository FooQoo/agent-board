//! `spec read`: file content at one commit, only for files the scope rules include.
//!
//! The content comes from git objects (`git cat-file blob`), never from the working tree, so
//! uncommitted edits and untracked files cannot be read and a draft's evidence matches the
//! commit it names. Nothing is written.

use std::path::PathBuf;

use serde::Serialize;

use super::model::CommitInfo;
use super::normalize_entry;
use super::repo::{Repo, Tree, Verdict};
use crate::business::store::FileStore;
use crate::domain::ProjectMeta;
use crate::error::CliError;

/// The most files one read prints.
pub const MAX_FILES: usize = 100;
/// The most content one read prints, in bytes: 1 MiB.
pub const MAX_BYTES: usize = 1024 * 1024;

/// What `spec read` was asked.
#[derive(Debug, Clone, Default)]
pub struct ReadRequest {
    /// Files, folders, `FILE:LINE`, or `FILE:START-END`.
    pub targets: Vec<String>,
    pub commit: Option<String>,
    pub folder: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadAnswer {
    pub commit: CommitInfo,
    pub files: Vec<FileSlice>,
    /// Excluded files skipped under the folders named as targets.
    pub skipped_excluded: usize,
}

/// The lines `start_line..=end_line` of one file (both 0 for an empty file).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSlice {
    pub path: String,
    pub start_line: usize,
    pub end_line: usize,
    pub total_lines: usize,
    /// The lines joined with `\n`, without a final line break.
    pub content: String,
}

impl FileSlice {
    /// What the file adds to the text output: its content plus, for each line, the line-number
    /// prefix (`{:>6}  `, 8 bytes) and the line break.
    pub(super) fn printed_size(&self) -> usize {
        let lines = if self.end_line == 0 {
            0
        } else {
            self.end_line - self.start_line + 1
        };
        self.content.len() + lines * 9
    }
}

type Lines = Option<(usize, usize)>;

/// `FILE`, `FILE:LINE`, or `FILE:START-END`.
fn parse_target(raw: &str) -> Result<(String, Lines), CliError> {
    let Some((path, tail)) = raw.rsplit_once(':') else {
        return Ok((raw.to_owned(), None));
    };
    let numbers: Vec<&str> = tail.split('-').collect();
    let is_range = (1..=2).contains(&numbers.len())
        && numbers
            .iter()
            .all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    if !is_range {
        return Ok((raw.to_owned(), None));
    }
    let invalid = |reason: &str| CliError::InvalidValue {
        field: "target".into(),
        reason: format!("\"{raw}\": {reason}"),
    };
    let number = |n: &str| {
        n.parse::<usize>()
            .map_err(|_| invalid("the line number is too large."))
    };
    let start = number(numbers[0])?;
    let end = numbers
        .get(1)
        .map(|n| number(n))
        .transpose()?
        .unwrap_or(start);
    if start == 0 {
        return Err(invalid("lines start at 1."));
    }
    if end < start {
        return Err(invalid("the end line is before the start line."));
    }
    Ok((path.to_owned(), Some((start, end))))
}

/// The lines of a text, without line breaks (a final one does not start another line).
pub(super) fn split_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    lines
}

/// The tracked, included files a target names, with its range, and how many excluded files a
/// folder target skipped.
fn expand(tree: &Tree, commit: &str, raw: &str) -> Result<(Vec<(String, Lines)>, usize), CliError> {
    let (raw_path, lines) = parse_target(raw)?;
    let path = normalize_entry(&raw_path)?;
    match tree.verdict(&path) {
        Some(Verdict::Included(_)) => return Ok((vec![(path, lines)], 0)),
        Some(Verdict::Excluded(reason)) => {
            return Err(CliError::SpecPathExcluded {
                path,
                reason: reason.as_str().to_owned(),
            });
        }
        None => {}
    }
    let mut included = Vec::new();
    let mut excluded = Vec::new();
    for (file, verdict) in tree.under(&path) {
        match verdict {
            Verdict::Included(_) => included.push((file.clone(), None)),
            Verdict::Excluded(reason) => excluded.push(*reason),
        }
    }
    let not_found = || CliError::SpecPathNotFound {
        path: path.clone(),
        commit: commit.to_owned(),
    };
    if lines.is_some() || (included.is_empty() && excluded.is_empty()) {
        return Err(not_found());
    }
    if included.is_empty() {
        return Err(CliError::SpecPathExcluded {
            path,
            reason: format!(
                "every file under it is excluded, such as {}",
                excluded[0].as_str()
            ),
        });
    }
    Ok((included, excluded.len()))
}

fn too_large(detail: String) -> CliError {
    CliError::SpecReadTooLarge { detail }
}

fn slice(path: String, text: &str, lines: Lines) -> Result<FileSlice, CliError> {
    let all = split_lines(text);
    let total = all.len();
    let (start, end) = match lines {
        Some((start, end)) if end > total => {
            let requested = if start == end {
                start.to_string()
            } else {
                format!("{start}-{end}")
            };
            return Err(CliError::SpecLinesOutOfRange {
                path,
                requested,
                lines: total,
            });
        }
        Some(range) => range,
        None if total == 0 => (0, 0),
        None => (1, total),
    };
    let content = if end == 0 {
        String::new()
    } else {
        all[start - 1..end].join("\n")
    };
    Ok(FileSlice {
        path,
        start_line: start,
        end_line: end,
        total_lines: total,
        content,
    })
}

pub fn read(
    files: &FileStore,
    project: &ProjectMeta,
    request: &ReadRequest,
) -> Result<ReadAnswer, CliError> {
    let repo = Repo::open(
        files,
        project,
        request.folder.as_deref(),
        request.commit.as_deref().unwrap_or("HEAD"),
    )?;
    let tree = repo.tree()?;
    let commit = repo.commit_info();
    let mut picks: Vec<(String, Lines)> = Vec::new();
    let mut skipped_excluded = 0;
    for target in &request.targets {
        let (found, skipped) = expand(&tree, &commit.short_sha, target)?;
        skipped_excluded += skipped;
        for pick in found {
            if !picks.contains(&pick) {
                picks.push(pick);
            }
        }
    }
    if picks.len() > MAX_FILES {
        return Err(too_large(format!(
            "{} files, and one read prints at most {MAX_FILES}",
            picks.len()
        )));
    }
    let mut slices = Vec::new();
    let mut bytes = 0;
    for (path, lines) in picks {
        let text = repo.blob_text(&path)?;
        let file = slice(path, &text, lines)?;
        bytes += file.printed_size();
        if bytes > MAX_BYTES {
            return Err(too_large("more than 1 MiB of printed output".into()));
        }
        slices.push(file);
    }
    Ok(ReadAnswer {
        commit,
        files: slices,
        skipped_excluded,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_parse_into_a_path_and_lines() {
        let parse = |t: &str| parse_target(t).unwrap();
        assert_eq!(parse("src/a.rs"), ("src/a.rs".into(), None));
        assert_eq!(parse("src/a.rs:7"), ("src/a.rs".into(), Some((7, 7))));
        assert_eq!(parse("src/a.rs:3-9"), ("src/a.rs".into(), Some((3, 9))));
        assert_eq!(parse("a:b"), ("a:b".into(), None));
        assert!(parse_target("src/a.rs:0").is_err());
        assert!(parse_target("src/a.rs:9-3").is_err());
    }

    #[test]
    fn lines_are_split_without_a_final_empty_line() {
        assert_eq!(split_lines("a\nb\n"), vec!["a", "b"]);
        assert_eq!(split_lines("a\r\nb"), vec!["a", "b"]);
        assert!(split_lines("").is_empty());
    }

    #[test]
    fn a_slice_keeps_the_asked_lines() {
        let file = slice("a".into(), "1\n2\n3\n", Some((2, 3))).unwrap();
        assert_eq!(
            (file.start_line, file.end_line, file.total_lines),
            (2, 3, 3)
        );
        assert_eq!(file.content, "2\n3");
        assert!(slice("a".into(), "1\n", Some((1, 2))).is_err());
    }

    #[test]
    fn the_printed_size_counts_the_prefix_and_the_line_break() {
        let file = slice("a".into(), "\n\n\n", None).unwrap();
        assert_eq!(file.content, "\n\n");
        assert_eq!(file.printed_size(), 2 + 3 * 9);
        assert_eq!(slice("a".into(), "", None).unwrap().printed_size(), 0);
    }
}
