//! `agboard spec diff`: a feature's saved spec compared with a newer commit. Each test runs the
//! real binary against a temporary data area and a git repository with two commits.

mod common;
mod spec_support;

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use spec_support::{Fixture, fixture, git, write};

const LOGIN_V1: &str = "pub fn login(user: &str) {\n    check_password(user);\n}\n\npub fn logout(user: &str) {\n    forget(user);\n}\n\npub fn lock(user: &str) {\n    block(user);\n}\n";
/// Two lines added at the top, logout changed, lock removed.
const LOGIN_V2: &str = "// Login.\n// Sessions.\npub fn login(user: &str) {\n    check_password(user);\n}\n\npub fn logout(user: &str) {\n    forget_all(user);\n}\n";
/// Only the two lines at the top.
const LOGIN_MOVED: &str = "// Login.\n// Sessions.\npub fn login(user: &str) {\n    check_password(user);\n}\n\npub fn logout(user: &str) {\n    forget(user);\n}\n\npub fn lock(user: &str) {\n    block(user);\n}\n";
const AUDIT: &str = "pub fn audit() {}\n";
const LOGIN_TEST: &str = "#[test]\nfn logs_in() {}\n";
const CATALOG: &str = "---\nkind: feature_catalog\ntitle: Features\n---\n\n# Features\n";
const AUTH_SPEC: &str = "product/03_features/01_AUTH/SPEC.md";

fn docs_dir(home: &Path) -> PathBuf {
    let project = fs::read_dir(home.join("shared/projects"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    project.join("docs")
}

fn head(fx: &Fixture) -> String {
    git(&fx.repo, &["rev-parse", "HEAD"])
}

fn spec(sha: &str) -> String {
    format!(
        "---\nid: AUTH\nkind: feature\ntitle: Authentication\ncode_refs:\n  - src/auth\nsource_commit: {sha}\n---\n\n# Authentication\n\n- Logs in [confirmed] `src/auth/login.rs:1-3#fn login`\n- Logs out [confirmed] `src/auth/login.rs:5-7#fn logout`\n- Locks [confirmed] `src/auth/login.rs:9-11#fn lock`\n- Audits [confirmed] `src/auth/audit.rs:1#fn audit`\n- Login is tested [test-read] `tests/login_test.rs:1-2#logs_in`\n- Locks out after five tries [unverified]\n"
    )
}

/// The first commit with the saved spec read at it; returns the fixture and that commit.
fn saved() -> (Fixture, String) {
    let fx = fixture(&[
        ("src/auth/login.rs", LOGIN_V1),
        ("src/auth/audit.rs", AUDIT),
        ("tests/login_test.rs", LOGIN_TEST),
        ("docs/readme.md", "Read me.\n"),
    ]);
    let first = head(&fx);
    let docs = docs_dir(&fx.home);
    write(&docs, "product/03_features/01_INDEX.mdx", CATALOG);
    write(&docs, AUTH_SPEC, &spec(&first));
    (fx, first)
}

fn commit(fx: &Fixture, files: &[(&str, Option<&str>)], message: &str) -> String {
    for (path, content) in files {
        match content {
            Some(content) => write(&fx.repo, path, content),
            None => fs::remove_file(fx.repo.join(path)).unwrap(),
        }
    }
    git(&fx.repo, &["add", "-A"]);
    git(&fx.repo, &["commit", "-q", "-m", message]);
    head(fx)
}

/// The second commit: the login file changed, the audit file removed, a test and an entry file
/// added, and an unrelated file changed.
fn second(fx: &Fixture) -> String {
    commit(
        fx,
        &[
            ("src/auth/login.rs", Some(LOGIN_V2)),
            ("src/auth/audit.rs", None),
            ("src/auth/session.rs", Some("pub fn session() {}\n")),
            ("tests/logout_test.rs", Some("#[test]\nfn logs_out() {}\n")),
            ("docs/readme.md", Some("Read me again.\n")),
            ("tools/build.rs", Some("fn main() {}\n")),
        ],
        "second",
    )
}

fn statement<'a>(answer: &'a Value, text: &str) -> &'a Value {
    answer["statements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["text"].as_str().unwrap().starts_with(text))
        .unwrap_or_else(|| panic!("no statement {text}: {answer}"))
}

#[test]
fn moved_changed_and_removed_evidence_are_told_apart() {
    let (fx, first) = saved();
    let now = second(&fx);
    let answer = fx.json(&["diff", "--feature", "AUTH"]);
    assert_eq!(answer["outcome"], "changed");
    assert_eq!(answer["base"]["sha"], first.as_str());
    assert_eq!(answer["commit"]["sha"], now.as_str());
    let counts = &answer["counts"];
    assert_eq!(counts["statements"], 6);
    assert_eq!(counts["same"], 2);
    assert_eq!(counts["moved"], 1);
    assert_eq!(counts["changed"], 1);
    assert_eq!(counts["removed"], 2);

    let login = statement(&answer, "Logs in");
    assert_eq!(login["change"], "moved");
    assert_eq!(
        login["references"][0]["now"],
        "src/auth/login.rs:3-5#fn login"
    );
    let logout = statement(&answer, "Logs out");
    assert_eq!(logout["change"], "changed");
    assert_eq!(
        logout["references"][0]["now"],
        "src/auth/login.rs:7-8#fn logout"
    );
    let lock = statement(&answer, "Locks `");
    assert_eq!(lock["change"], "removed");
    assert!(
        lock["references"][0]["detail"]
            .as_str()
            .unwrap()
            .contains("fn lock")
    );
    let audit = statement(&answer, "Audits");
    assert_eq!(audit["change"], "removed");
    // Unchanged statements are counted, not listed.
    assert_eq!(answer["statements"].as_array().unwrap().len(), 4);
}

#[test]
fn added_and_removed_files_of_the_entries_and_tests_are_candidates() {
    let (fx, _) = saved();
    second(&fx);
    let answer = fx.json(&["diff", "--feature", "AUTH"]);
    let files: Vec<(String, String, String)> = answer["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["path"].as_str().unwrap().to_string(),
                f["change"].as_str().unwrap().to_string(),
                f["relation"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let expected = [
        ("src/auth/audit.rs", "removed", "entry"),
        ("src/auth/session.rs", "added", "entry"),
        ("tests/logout_test.rs", "added", "test"),
    ];
    let expected: Vec<(String, String, String)> = expected
        .iter()
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
        .collect();
    assert_eq!(files, expected);
    assert_eq!(answer["counts"]["files"], 3);
}

#[test]
fn a_new_test_alone_makes_the_spec_differ() {
    let (fx, _) = saved();
    commit(
        &fx,
        &[("tests/logout_test.rs", Some("#[test]\nfn logs_out() {}\n"))],
        "test",
    );
    let answer = fx.json(&["diff", "--feature", "AUTH"]);
    assert_eq!(answer["outcome"], "changed");
    assert_eq!(answer["counts"]["changed"], 0);
    assert_eq!(answer["files"][0]["path"], "tests/logout_test.rs");
}

#[test]
fn nothing_relevant_changed_means_no_new_spec() {
    let (fx, first) = saved();
    let answer = fx.json(&["diff", "--feature", "AUTH", "--commit", &first]);
    assert_eq!(answer["outcome"], "same");
    commit(
        &fx,
        &[
            ("docs/readme.md", Some("Read me again.\n")),
            ("src/other.rs", Some("fn other() {}\n")),
        ],
        "unrelated",
    );
    let draft = fx.home.parent().unwrap().join("update.md");
    let draft_arg = draft.to_str().unwrap();
    let answer = fx.json(&["diff", "--feature", "AUTH", "--write-draft", draft_arg]);
    assert_eq!(answer["outcome"], "same");
    assert_eq!(answer["counts"]["same"], 6);
    assert!(answer["statements"].as_array().unwrap().is_empty());
    assert!(answer["files"].as_array().unwrap().is_empty());
    assert_eq!(answer["draft"], Value::Null);
    assert!(!draft.exists(), "no draft is written when nothing differs");

    let (code, out, err) = fx.spec(&["diff", "--feature", "AUTH"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Result: same."), "{out}");
    assert!(out.contains("no new spec is needed"), "{out}");
}

#[test]
fn only_moved_evidence_gives_a_draft_that_checks_and_saves_over_the_spec() {
    let (fx, _) = saved();
    let now = commit(&fx, &[("src/auth/login.rs", Some(LOGIN_MOVED))], "moved");
    let draft = fx.home.parent().unwrap().join("update.md");
    let draft_arg = draft.to_str().unwrap();
    let answer = fx.json(&["diff", "--feature", "AUTH", "--write-draft", draft_arg]);
    assert_eq!(answer["outcome"], "moved");
    assert_eq!(answer["counts"]["moved"], 3);
    let text = fs::read_to_string(&draft).unwrap();
    assert!(text.contains(&format!("source_commit: {now}")), "{text}");
    assert!(text.contains("`src/auth/login.rs:3-5#fn login`"), "{text}");
    assert!(text.contains("`src/auth/login.rs:7-9#fn logout`"), "{text}");
    assert!(text.contains("`src/auth/login.rs:11-13#fn lock`"), "{text}");
    assert!(text.contains("`src/auth/audit.rs:1#fn audit`"), "{text}");

    let check = fx.json(&["check", draft_arg]);
    assert_eq!(check["ok"], true, "{check}");

    // Writing the draft changed nothing in the Docs.
    let docs = docs_dir(&fx.home);
    let before = fs::read_to_string(docs.join(AUTH_SPEC)).unwrap();
    assert!(before.contains("`src/auth/login.rs:1-3#fn login`"));

    // The draft is never written over an existing file, nor inside the Docs.
    let (code, error) = fx.error(&["diff", "--feature", "AUTH", "--write-draft", draft_arg]);
    assert_eq!((code, error.as_str()), (2, "invalid_value"));
    let inside = docs.join("product/update.md");
    let (code, error) = fx.error(&[
        "diff",
        "--feature",
        "AUTH",
        "--write-draft",
        inside.to_str().unwrap(),
    ]);
    assert_eq!((code, error.as_str()), (2, "invalid_value"));
    assert!(!inside.exists());

    // Saving the reviewed update replaces the spec, from the revision diff reported.
    let base = answer["specRevision"].as_str().unwrap();
    let saved = fx.json(&["save", draft_arg, "--feature", "AUTH", "--base", base]);
    assert_eq!(saved["replaced"], true);
    let after = fs::read_to_string(docs.join(AUTH_SPEC)).unwrap();
    assert_eq!(after, text);
    let again = fx.json(&["diff", "--feature", "AUTH"]);
    assert_eq!(again["outcome"], "same");
}

#[test]
fn a_renamed_file_moves_its_evidence() {
    let (fx, _) = saved();
    git(&fx.repo, &["mv", "src/auth/audit.rs", "src/auth/audits.rs"]);
    git(&fx.repo, &["commit", "-q", "-m", "rename"]);
    let answer = fx.json(&["diff", "--feature", "AUTH"]);
    let audit = statement(&answer, "Audits");
    assert_eq!(audit["change"], "moved");
    assert_eq!(
        audit["references"][0]["now"],
        "src/auth/audits.rs:1#fn audit"
    );
    assert_eq!(answer["files"][0]["change"], "renamed");
    assert_eq!(answer["files"][0]["from"], "src/auth/audit.rs");
}

#[test]
fn without_a_spec_or_its_commit_the_answer_is_to_read_from_the_start() {
    let (fx, _) = saved();
    let docs = docs_dir(&fx.home);
    let answer = fx.json(&["diff", "--feature", "NEWF"]);
    assert_eq!(answer["outcome"], "no_baseline");
    assert!(
        answer["reason"]
            .as_str()
            .unwrap()
            .contains("does not exist")
    );

    let without = spec("x").replace("source_commit: x\n", "");
    write(&docs, AUTH_SPEC, &without);
    let answer = fx.json(&["diff", "--feature", "AUTH"]);
    assert_eq!(answer["outcome"], "no_baseline");
    assert!(
        answer["reason"]
            .as_str()
            .unwrap()
            .contains("no source_commit")
    );

    write(
        &docs,
        AUTH_SPEC,
        &spec("0123456789abcdef0123456789abcdef01234567"),
    );
    let answer = fx.json(&["diff", "--feature", "AUTH"]);
    assert_eq!(answer["outcome"], "no_baseline");
    let (code, out, _) = fx.spec(&["diff", "--feature", "AUTH"]);
    assert_eq!(code, 0);
    assert!(out.contains("Result: no baseline."), "{out}");
    assert!(
        out.contains("Write the current spec from the start"),
        "{out}"
    );
}

#[test]
fn the_text_report_lists_each_kind_of_change() {
    let (fx, _) = saved();
    second(&fx);
    let (code, out, err) = fx.spec(&["diff", "--feature", "AUTH"]);
    assert_eq!(code, 0, "{err}");
    for line in [
        "Statements: 6 (same 2, moved 1, changed 1, removed 2)",
        "Evidence removed:",
        "Evidence changed (the behavior may differ):",
        "Evidence moved (same content):",
        "moved src/auth/login.rs:1-3#fn login -> src/auth/login.rs:3-5#fn login",
        "- tests/logout_test.rs (test, added)",
        "Result: changed.",
    ] {
        assert!(out.contains(line), "missing {line:?} in:\n{out}");
    }
}
