//! What one item of a draft says: its status tags and its evidence references.

use serde::Serialize;

/// The state a statement is in, written as a `[tag]` in the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Status {
    #[serde(rename = "confirmed")]
    Confirmed,
    #[serde(rename = "unverified")]
    Unverified,
    #[serde(rename = "conflict")]
    Conflict,
    #[serde(rename = "test-read")]
    TestRead,
    #[serde(rename = "test-passed")]
    TestPassed,
    #[serde(rename = "test-failed")]
    TestFailed,
}

impl Status {
    pub const ALL: [Status; 6] = [
        Status::Confirmed,
        Status::Unverified,
        Status::Conflict,
        Status::TestRead,
        Status::TestPassed,
        Status::TestFailed,
    ];

    /// The id and the Japanese alias of the tag.
    fn names(self) -> [&'static str; 2] {
        match self {
            Status::Confirmed => ["confirmed", "確認済み"],
            Status::Unverified => ["unverified", "未確認"],
            Status::Conflict => ["conflict", "矛盾"],
            Status::TestRead => ["test-read", "テスト未実行"],
            Status::TestPassed => ["test-passed", "テスト成功"],
            Status::TestFailed => ["test-failed", "テスト失敗"],
        }
    }

    /// The tag id, as written in JSON.
    pub fn id(self) -> &'static str {
        self.names()[0]
    }

    fn from_tag(tag: &str) -> Option<Status> {
        let tag = tag.trim().to_ascii_lowercase();
        Status::ALL
            .into_iter()
            .find(|s| s.names().contains(&tag.as_str()))
    }

    /// Whether a statement in this status must point at code or tests.
    pub fn needs_evidence(self) -> bool {
        self != Status::Unverified
    }
}

/// An inline code span of the form `PATH:START[-END][#SYMBOL]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::business::specs) struct Reference {
    pub text: String,
    pub path: String,
    pub start: usize,
    pub end: usize,
    pub symbol: Option<String>,
    /// The path is absolute or climbs out of the repository with `..`.
    pub outside_repo: bool,
}

/// An item split into its status tags, its references, and its text without the tags.
#[derive(Debug, Default)]
pub(super) struct Analysis {
    pub statuses: Vec<Status>,
    pub references: Vec<Reference>,
    pub text: String,
}

enum Segment<'a> {
    Text(&'a str),
    /// The text between the backticks, and how many backticks fence it.
    Code(&'a str, usize),
}

fn segments(text: &str) -> Vec<Segment<'_>> {
    let mut out = Vec::new();
    let (mut plain_from, mut i) = (0, 0);
    while let Some(offset) = text[i..].find('`') {
        let open = i + offset;
        let n = text[open..].chars().take_while(|c| *c == '`').count();
        let mut search = open + n;
        let close = loop {
            let Some(next) = text[search..].find('`') else {
                break None;
            };
            let at = search + next;
            let run = text[at..].chars().take_while(|c| *c == '`').count();
            if run == n {
                break Some(at);
            }
            search = at + run;
        };
        match close {
            Some(at) => {
                out.push(Segment::Text(&text[plain_from..open]));
                out.push(Segment::Code(&text[open + n..at], n));
                i = at + n;
                plain_from = i;
            }
            None => i = open + n,
        }
    }
    out.push(Segment::Text(&text[plain_from..]));
    out
}

/// Takes the known `[tag]`s out of a text outside code.
fn strip_tags(text: &str, statuses: &mut Vec<Status>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let status = after
            .find(']')
            .and_then(|close| Status::from_tag(&after[..close]).map(|s| (s, close)));
        match status {
            Some((status, close)) => {
                statuses.push(status);
                rest = &after[close + 1..];
            }
            None => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn digits(text: &str) -> Option<usize> {
    (!text.is_empty() && text.chars().all(|c| c.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

/// The path as `spec read` takes it: `//` and `.` segments collapse. The flag is set for an
/// absolute path or one with `..`.
fn normalize_path(path: &str) -> (String, bool) {
    let parts: Vec<&str> = path
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    let outside = path.starts_with('/') || parts.is_empty() || parts.contains(&"..");
    (parts.join("/"), outside)
}

fn reference(span: &str) -> Option<Reference> {
    // The path ends at the first colon, so a `#` in it is part of the path; the symbol comes
    // after the line numbers.
    let (path, tail) = span.split_once(':')?;
    if path.is_empty() || path.chars().any(|c| c.is_whitespace() || c == '`') {
        return None;
    }
    let (lines, symbol) = match tail.split_once('#') {
        Some((_, "")) => return None,
        Some((lines, symbol)) => (lines, Some(symbol.to_owned())),
        None => (tail, None),
    };
    let (start, end) = match lines.split_once('-') {
        Some((start, end)) => (digits(start)?, digits(end)?),
        None => {
            let line = digits(lines)?;
            (line, line)
        }
    };
    let (normal, outside_repo) = normalize_path(path);
    Some(Reference {
        text: span.to_owned(),
        path: if outside_repo {
            path.to_owned()
        } else {
            normal
        },
        start,
        end,
        symbol,
        outside_repo,
    })
}

pub(super) fn analyze(item: &str) -> Analysis {
    let mut analysis = Analysis::default();
    let mut text = String::new();
    for segment in segments(item) {
        match segment {
            Segment::Text(plain) => text.push_str(&strip_tags(plain, &mut analysis.statuses)),
            Segment::Code(code, n) => {
                let ticks = "`".repeat(n);
                text.push_str(&format!("{ticks}{code}{ticks}"));
                if n == 1 {
                    analysis.references.extend(reference(code));
                }
            }
        }
    }
    analysis.text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    analysis
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_found_outside_code_only() {
        let a = analyze("Logs in [confirmed] `[unverified]` and `a.rs:1-2`.");
        assert_eq!(a.statuses, vec![Status::Confirmed]);
        assert_eq!(a.text, "Logs in `[unverified]` and `a.rs:1-2`.");
        let a = analyze("[確認済み] [テスト成功] [other] text");
        assert_eq!(a.statuses, vec![Status::Confirmed, Status::TestPassed]);
        assert_eq!(a.text, "[other] text");
    }

    #[test]
    fn references_are_code_spans_with_a_path_and_lines() {
        let a = analyze("`src/a.rs:10-20` `src/b.rs:7#run` `x.rs:3-1#` `cargo test` ``c.rs:1``");
        let got: Vec<(&str, usize, usize, Option<&str>)> = a
            .references
            .iter()
            .map(|r| (r.path.as_str(), r.start, r.end, r.symbol.as_deref()))
            .collect();
        assert_eq!(
            got,
            vec![("src/a.rs", 10, 20, None), ("src/b.rs", 7, 7, Some("run"))]
        );
    }

    #[test]
    fn paths_are_normalized_and_a_hash_in_a_path_is_kept() {
        let one = |s: &str| analyze(s).references.into_iter().next().unwrap();
        assert_eq!(one("`./src//a.rs:3`").path, "src/a.rs");
        let r = one("`c#/a.cs:3`");
        assert_eq!((r.path.as_str(), r.start, r.symbol), ("c#/a.cs", 3, None));
        let r = one("`c#/a.cs:3-4#Run::go`");
        assert_eq!(r.symbol.as_deref(), Some("Run::go"));
        assert!(one("`../a.rs:3`").outside_repo);
        assert!(one("`/etc/a.rs:3`").outside_repo);
        assert!(one("`a/../b.rs:3`").outside_repo);
        assert!(!one("`a.rs:3`").outside_repo);
    }
}
