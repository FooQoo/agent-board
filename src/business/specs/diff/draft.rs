//! The draft `spec diff --write-draft` starts the update from: the saved spec, with
//! `source_commit` set to the compared commit and each moved reference pointing at its new
//! lines. Changed and removed statements are left as they were, for the chat to read again.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::business::store::io;
use crate::error::CliError;

/// The spec text with `source_commit` replaced in the front matter and every inline code span
/// in `moved` (old reference text to new) replaced in the body.
pub(super) fn rewrite(spec: &str, commit: &str, moved: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(spec.len());
    let mut in_front = false;
    for (index, line) in spec.split_inclusive('\n').enumerate() {
        let bare = line.trim_end_matches(['\n', '\r']);
        if index == 0 && bare.trim_end() == "---" {
            in_front = true;
            out.push_str(line);
            continue;
        }
        if in_front {
            if bare.trim_end() == "---" {
                in_front = false;
            } else if bare.starts_with("source_commit:") {
                let end = &line[bare.len()..];
                out.push_str(&format!("source_commit: {commit}{end}"));
                continue;
            }
            out.push_str(line);
            continue;
        }
        // One pass over the code spans, so a reference moved onto another's old place is not
        // moved twice. The last part after an odd backtick is not a closed span.
        let parts: Vec<&str> = line.split('`').collect();
        let last = parts.len() - 1;
        let parts: Vec<&str> = parts
            .iter()
            .enumerate()
            .map(|(i, part)| match moved.get(*part) {
                Some(new) if i % 2 == 1 && i < last => new.as_str(),
                _ => part,
            })
            .collect();
        out.push_str(&parts.join("`"));
    }
    out
}

/// Write the draft to a new file outside the Docs folder `docs`; an existing file is never
/// replaced, and a failed write leaves no file.
pub(super) fn write_new(path: &Path, docs: &Path, text: &str) -> Result<(), CliError> {
    let label = path.display().to_string();
    let invalid = |reason: String| CliError::InvalidValue {
        field: "write-draft".into(),
        reason,
    };
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    if let (Ok(parent), Ok(docs)) = (parent.canonicalize(), docs.canonicalize())
        && parent.starts_with(&docs)
    {
        return Err(invalid(format!(
            "{label} is inside the project's Docs; write the draft outside them and save it with spec save."
        )));
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| match e.kind() {
            ErrorKind::AlreadyExists => {
                invalid(format!("{label} already exists; give a new file."))
            }
            _ => io::write_error(&label, e),
        })?;
    file.write_all(text.as_bytes()).map_err(|e| {
        drop(std::fs::remove_file(path));
        io::write_error(&label, e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_commit_and_moved_references_are_rewritten() {
        let spec = "---\nid: A\nsource_commit: aaa\n---\n\n- [confirmed] Runs `src/a.rs:3-4#run`.\n- [confirmed] Stops `src/a.rs:9`.\n";
        let moved = HashMap::from([("src/a.rs:3-4#run".to_owned(), "src/b.rs:5-6#run".to_owned())]);
        let got = rewrite(spec, "bbb", &moved);
        assert_eq!(
            got,
            "---\nid: A\nsource_commit: bbb\n---\n\n- [confirmed] Runs `src/b.rs:5-6#run`.\n- [confirmed] Stops `src/a.rs:9`.\n"
        );
    }

    #[test]
    fn swapped_references_move_once() {
        let moved = HashMap::from([
            ("a.rs:1".to_owned(), "a.rs:2".to_owned()),
            ("a.rs:2".to_owned(), "a.rs:1".to_owned()),
        ]);
        assert_eq!(
            rewrite("- `a.rs:1` and `a.rs:2` `a.rs:1", "c", &moved),
            "- `a.rs:2` and `a.rs:1` `a.rs:1"
        );
    }

    #[test]
    fn a_source_commit_line_in_the_body_is_kept() {
        let spec = "---\nid: A\n---\nsource_commit: x\n";
        assert_eq!(rewrite(spec, "bbb", &HashMap::new()), spec);
    }
}
