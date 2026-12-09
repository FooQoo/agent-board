//! Each stored file has one writer (see "Who writes each file" in
//! docs/dev/concepts/saving-and-recovery.md). These checks search the sources, so a new direct
//! writer fails here instead of slipping past the save entry points.

use std::fs;
use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "tests") {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let name = path.file_name().unwrap().to_string_lossy();
            if name != "tests.rs" && !name.ends_with("_tests.rs") {
                out.push(path);
            }
        }
    }
}

/// Every non-test source file below `src/<dir>`, with its path relative to `src/` and its code
/// up to the first `#[cfg(test)]`, without comment lines.
fn code_below(dir: &str) -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src.join(dir), &mut files);
    files
        .into_iter()
        .map(|path| {
            let text = fs::read_to_string(&path).unwrap();
            let code = text
                .split("#[cfg(test)]")
                .next()
                .unwrap()
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            let relative = path
                .strip_prefix(&src)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            (relative, code)
        })
        .collect()
}

fn offenders(dir: &str, calls: &[&str], allowed: &[&str]) -> Vec<String> {
    code_below(dir)
        .into_iter()
        .filter(|(path, _)| !allowed.iter().any(|allowed| path.starts_with(allowed)))
        .filter_map(|(path, code)| {
            let found: Vec<_> = calls.iter().filter(|call| code.contains(*call)).collect();
            (!found.is_empty()).then(|| format!("{path}: {found:?}"))
        })
        .collect()
}

#[test]
fn only_the_save_entry_reaches_the_journals() {
    let found = offenders(
        "",
        &[
            "save_pair_locked(",
            "save_pair_with_hook_locked(",
            "save_batch_locked(",
            "save_batch_reporting(",
        ],
        &["business/store/transaction", "business/store/ops/save"],
    );
    assert!(found.is_empty(), "call the save entry instead: {found:?}");
}

#[test]
fn operations_write_files_only_where_the_table_allows() {
    // The task pair, task folders, agents.json, and connections.json have their own entries;
    // these files write only the files named beside them.
    let found: Vec<_> = [
        "business/store/ops",
        "business/tasks",
        "business/epics",
        "business/decisions",
        "business/results",
        "business/completion",
        "business/versions",
    ]
    .into_iter()
    .flat_map(|dir| {
        offenders(
            dir,
            &[
                "write_atomic(",
                "write_json(",
                "fs::write(",
                "fs::rename(",
                "remove_dir_all(",
            ],
            &[
                // the message files themselves, read and written by their own store
                "business/decisions/record/",
                "business/store/ops/save/",
                // project.json
                "business/store/ops/mod.rs",
                // agents.json and connections.json
                "business/store/ops/assignment/store.rs",
                // EPIC.md, epic.json, and epic folders
                "business/epics/",
                // task images
                "business/store/ops/attachment.rs",
                // message folders and their images
                "business/decisions/send.rs",
                "business/decisions/ask.rs",
                "business/decisions/answer_images.rs",
                // the release notes document
                "business/versions/release_doc.rs",
            ],
        )
    })
    .collect();
    assert!(found.is_empty(), "use the save entry for these: {found:?}");
}

#[test]
fn only_the_system_layer_and_the_board_save_write_the_database() {
    let found: Vec<_> = code_below("")
        .into_iter()
        .filter(|(path, code)| {
            // The database opening lives in the foundation, and the board state is written by the
            // business layer's file intents, its project rows, its records, and its summaries (with the test
            // helper that edits records as a test damages a file).
            !path.starts_with("system/")
                && !path.starts_with("foundation/database/")
                && path != "business/store/file_intents.rs"
                && path != "business/store/project_rows.rs"
                && path != "business/store/records.rs"
                && path != "business/store/records/test_fs.rs"
                && path != "business/store/notify/rows.rs"
                && code.contains("rusqlite")
                && (code.contains(".execute(") || code.contains(".execute_batch("))
        })
        .map(|(path, _)| path)
        .collect();
    assert!(
        found.is_empty(),
        "write agboard.db through the system layer: {found:?}"
    );
}
