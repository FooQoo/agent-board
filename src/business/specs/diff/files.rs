//! The files of a feature's entries and tests that were added, removed, or renamed: candidates
//! a spec may need to cover even though none of its references points at them.

use std::collections::BTreeSet;

use super::super::git::PathChange;
use super::super::repo::{Tree, Verdict};
use super::model::{FileChangeKind, FileDiff, Relation};

/// Folder names and file-name parts that mark a test.
const TEST_FOLDERS: [&str; 7] = [
    "test",
    "tests",
    "__tests__",
    "e2e",
    "spec",
    "specs",
    "testdata",
];

/// Whether a path looks like a test, by its folders or its file name.
pub(super) fn is_test(path: &str) -> bool {
    let mut parts: Vec<&str> = path.split('/').collect();
    let name = parts.pop().unwrap_or_default().to_ascii_lowercase();
    parts
        .iter()
        .any(|p| TEST_FOLDERS.contains(&p.to_ascii_lowercase().as_str()))
        || name.contains("test")
        || name.contains(".spec.")
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn covers(entry: &str, path: &str) -> bool {
    path == entry || path.strip_prefix(entry).is_some_and(|r| r.starts_with('/'))
}

/// What a file is to the feature, if anything.
fn relation(path: &str, entries: &[String], test_folders: &BTreeSet<String>) -> Option<Relation> {
    if entries.iter().any(|e| covers(e, path)) {
        return Some(Relation::Entry);
    }
    (is_test(path) && test_folders.contains(folder(path))).then_some(Relation::Test)
}

fn included(tree: &Tree, path: &str) -> bool {
    matches!(tree.verdict(path), Some(Verdict::Included(_)))
}

/// The added, removed, and renamed files under the entries, and the tests added or removed
/// beside the tests the spec cites (`cited` lists every file the spec points at).
pub(super) fn related(
    changes: &[PathChange],
    entries: &[String],
    cited: &BTreeSet<String>,
    old_tree: &Tree,
    new_tree: &Tree,
) -> Vec<FileDiff> {
    let test_folders: BTreeSet<String> = cited
        .iter()
        .filter(|p| is_test(p))
        .map(|p| folder(p).to_owned())
        .collect();
    let mut files = Vec::new();
    for change in changes {
        let (path, kind, from) = match change.status {
            'A' | 'C' => (&change.new, FileChangeKind::Added, None),
            'D' => (&change.old, FileChangeKind::Removed, None),
            'R' => (
                &change.new,
                FileChangeKind::Renamed,
                Some(change.old.clone()),
            ),
            _ => continue,
        };
        let tree = if kind == FileChangeKind::Removed {
            old_tree
        } else {
            new_tree
        };
        if !included(tree, path) {
            continue;
        }
        let relation = relation(path, entries, &test_folders).or_else(|| {
            from.as_deref()
                .and_then(|old| relation(old, entries, &test_folders))
        });
        let Some(relation) = relation else {
            continue;
        };
        files.push(FileDiff {
            path: path.clone(),
            change: kind,
            from,
            relation,
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_are_known_by_folder_or_name() {
        assert!(is_test("tests/spec_save.rs"));
        assert!(is_test("e2e/tests/docs/live.spec.ts"));
        assert!(is_test("src/docs/watch_test.go"));
        assert!(is_test("web/src/a.test.tsx"));
        assert!(!is_test("src/docs/watch.rs"));
        assert!(!is_test("src/specs.rs"));
    }

    #[test]
    fn a_file_is_related_by_entry_or_by_a_cited_test_folder() {
        let entries = vec!["src/docs".to_owned()];
        let folders: BTreeSet<String> = ["tests".to_owned()].into();
        assert_eq!(
            relation("src/docs/new.rs", &entries, &folders),
            Some(Relation::Entry)
        );
        assert_eq!(relation("src/docsx/new.rs", &entries, &folders), None);
        assert_eq!(
            relation("tests/docs_new.rs", &entries, &folders),
            Some(Relation::Test)
        );
        assert_eq!(
            relation("tests/fixtures/data.json", &entries, &folders),
            None
        );
        assert_eq!(relation("e2e/new.spec.ts", &entries, &folders), None);
    }
}
