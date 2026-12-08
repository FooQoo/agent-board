use super::*;

#[test]
fn spec_messages_and_reasons_follow_the_design_table() {
    let got: Vec<(String, String)> = all_errors()
        .iter()
        .filter(|e| e.code().starts_with("spec_"))
        .map(|e| (e.message(), e.reason()))
        .collect();
    let expected: Vec<(&str, &str)> = vec![
        (
            "feature id \"auth\" is invalid.",
            "A feature id starts with an upper-case letter and has only upper-case letters, digits, and underscores, such as AUTH_LOGIN.",
        ),
        (
            "feature AUTH has no entry to read.",
            "Name the code to read with --entry PATH (a repository-relative file or folder), once for each entry.",
        ),
        (
            "no entry exists in the scope at commit abc1234.",
            "Every entry was missing or fully excluded: src/a.rs (not found); src/b.rs (only excluded files). Check the paths with git ls-tree, or name others with --entry.",
        ),
        (
            "commit \"nope\" not found.",
            "Give a commit, tag, or branch of the repository with --commit, or leave it out to use HEAD.",
        ),
        (
            "/work is not inside a git repository.",
            "Bind a folder inside a git repository to the project, or choose one with --folder.",
        ),
        (
            "/other is not a bound folder of the project.",
            "Choose a folder bound to project demo (see \"agboard project ls\"), or bind it with \"agboard project bind\".",
        ),
        ("git could not finish.", "git timed out."),
        (
            ".env is excluded from the scope (secret).",
            "Files that hold secrets, dependencies, generated output, binaries, or more than 1 MiB are never read. Name a source file, test, or document instead.",
        ),
        (
            "src/new.rs is not tracked at commit abc1234.",
            "Only files committed at the commit can be read; uncommitted and untracked files are not. Check the path with git ls-tree, or give another commit with --commit.",
        ),
        (
            "src/a.rs has 8 lines; lines 10-20 are out of range.",
            "Give lines inside the file, as FILE:START-END with 1 <= START <= END <= the number of lines, or leave the range out to read the whole file.",
        ),
        (
            "too much to read at once: more than 100 files.",
            "Narrow the targets: name fewer files or folders, or give line ranges with FILE:START-END. One read is at most 100 files and 1 MiB.",
        ),
        (
            "the draft cannot be checked.",
            "Give --commit or source_commit.",
        ),
        (
            "the draft draft.md has 2 problem(s) in spec check.",
            "Only a draft that passes spec check is saved. Fix it until spec check prints Result: OK, then save again. Nothing was written.",
        ),
        (
            "features/AUTH/SPEC.md was not saved.",
            "The spec file was changed after the review started. Nothing was written. Run spec scope again, review the draft against the spec file as it is now, and save with its new destination revision.",
        ),
    ];
    let expected: Vec<(String, String)> = expected
        .into_iter()
        .map(|(m, r)| (m.to_string(), r.to_string()))
        .collect();
    assert_eq!(got, expected);
}
