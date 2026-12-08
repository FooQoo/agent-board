//! `agboard spec read`: files at a commit, within the scope rules. Each test runs the real
//! binary against a temporary data area and a small git repository.

mod common;
mod spec_support;

use spec_support::{fixture, git, write};

const LOGIN: &str = "fn login() {\n    check();\n}\n\nfn logout() {}\n";

fn repo() -> spec_support::Fixture {
    fixture(&[
        ("src/login.rs", LOGIN),
        ("src/auth/mod.rs", "pub mod a;\n"),
        ("src/auth/a.rs", "fn a() {}\n"),
        ("src/auth/.env", "TOKEN=secret\n"),
        ("src/tabs.rs", "a\tb\n\u{1b}[31mred\n"),
    ])
}

#[test]
fn reads_a_line_range_with_numbers() {
    let fx = repo();
    let (code, out, err) = fx.spec(&["read", "src/login.rs:2-3"]);
    assert_eq!(code, 0, "{err}");
    let sha = git(&fx.repo, &["rev-parse", "HEAD"]);
    assert!(out.starts_with(&format!("Commit: {sha} ({}, from HEAD)\n", &sha[..7])));
    assert!(out.contains("==> src/login.rs (lines 2-3 of 5)\n"));
    assert!(out.contains("     2      check();\n     3  }\n"));
    assert!(!out.contains("fn login"));
}

#[test]
fn a_single_line_and_the_whole_file() {
    let fx = repo();
    let json = fx.json(&["read", "src/login.rs:5", "src/login.rs"]);
    let files = json["files"].as_array().unwrap();
    assert_eq!(files[0]["startLine"], 5);
    assert_eq!(files[0]["content"], "fn logout() {}");
    assert_eq!(files[1]["startLine"], 1);
    assert_eq!(files[1]["endLine"], 5);
    assert_eq!(files[1]["totalLines"], 5);
}

#[test]
fn a_folder_skips_and_counts_excluded_files() {
    let fx = repo();
    let json = fx.json(&["read", "src/auth"]);
    let paths: Vec<&str> = json["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, vec!["src/auth/a.rs", "src/auth/mod.rs"]);
    assert_eq!(json["skippedExcluded"], 1);
    let (_, out, _) = fx.spec(&["read", "src/auth"]);
    assert!(out.contains("Skipped excluded files: 1"));
    assert!(!out.contains("TOKEN"));
}

#[test]
fn json_has_the_documented_shape() {
    let fx = repo();
    let json = fx.json(&["read", "--commit", "main", "src/login.rs:1-1"]);
    let sha = git(&fx.repo, &["rev-parse", "HEAD"]);
    assert_eq!(json["commit"]["sha"], sha.as_str());
    assert_eq!(json["commit"]["shortSha"], &sha[..7]);
    assert_eq!(json["commit"]["requested"], "main");
    assert_eq!(json["files"][0]["path"], "src/login.rs");
    assert_eq!(json["files"][0]["content"], "fn login() {");
    assert_eq!(json["skippedExcluded"], 0);
}

#[test]
fn an_excluded_file_is_refused() {
    let fx = repo();
    assert_eq!(
        fx.error(&["read", "src/auth/.env"]),
        (1, "spec_path_excluded".into())
    );
    let (_, _, err) = fx.spec(&["read", "src/auth/.env"]);
    assert!(
        err.contains("src/auth/.env") && err.contains("secret"),
        "{err}"
    );
}

#[test]
fn only_committed_files_are_readable() {
    let fx = repo();
    write(&fx.repo, "src/new.rs", "fn new() {}\n");
    assert_eq!(
        fx.error(&["read", "src/new.rs"]),
        (1, "spec_path_not_found".into())
    );
    assert_eq!(
        fx.error(&["read", "src/nothing"]),
        (1, "spec_path_not_found".into())
    );
    write(&fx.repo, "src/login.rs", "changed\n");
    let (code, out, err) = fx.spec(&["read", "src/login.rs"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("fn login() {") && !out.contains("changed"));
}

#[test]
fn lines_past_the_end_are_refused() {
    let fx = repo();
    assert_eq!(
        fx.error(&["read", "src/login.rs:4-9"]),
        (1, "spec_lines_out_of_range".into())
    );
    let (_, _, err) = fx.spec(&["read", "src/login.rs:9"]);
    assert!(err.contains("5 lines"), "{err}");
    assert_eq!(
        fx.error(&["read", "src/login.rs:4-2"]),
        (2, "invalid_value".into())
    );
}

#[test]
fn control_characters_are_escaped_but_tabs_stay() {
    let fx = repo();
    let (code, out, err) = fx.spec(&["read", "src/tabs.rs"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("a\tb"));
    assert!(!out.contains('\u{1b}'));
    assert!(out.contains("\\u{1b}[31mred"));
}

#[test]
fn too_many_files_are_refused() {
    let files: Vec<(String, String)> = (0..101)
        .map(|i| (format!("many/f{i:03}.rs"), "x\n".to_string()))
        .collect();
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, c)| (p.as_str(), c.as_str()))
        .collect();
    let fx = fixture(&files);
    assert_eq!(
        fx.error(&["read", "many"]),
        (1, "spec_read_too_large".into())
    );
}

#[test]
fn too_much_content_is_refused() {
    let big = format!("{}\n", "x".repeat(99)).repeat(6000);
    let fx = fixture(&[("a.txt", big.as_str()), ("b.txt", big.as_str())]);
    assert_eq!(
        fx.error(&["read", "a.txt", "b.txt"]),
        (1, "spec_read_too_large".into())
    );
    let (code, _, err) = fx.spec(&["read", "a.txt"]);
    assert_eq!(code, 0, "{err}");
}

#[test]
fn many_blank_lines_count_their_printed_size() {
    // 120000 short lines are 120 KB of content but over 1 MiB once numbered.
    let blank = "\n".repeat(120_000);
    let fx = fixture(&[("blank.txt", blank.as_str())]);
    assert_eq!(
        fx.error(&["read", "blank.txt"]),
        (1, "spec_read_too_large".into())
    );
    let (code, out, err) = fx.spec(&["read", "blank.txt:1-1000"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.len() < 1024 * 1024);
}

#[test]
fn a_file_name_with_a_line_break_cannot_forge_a_line() {
    let fx = fixture(&[("d/a\nCommit: forged.rs", "x\n")]);
    let (code, out, err) = fx.spec(&["read", "d"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("==> d/a\\nCommit: forged.rs (lines 1-1 of 1)\n"),
        "{out}"
    );
    assert!(
        !out.lines().any(|l| l.starts_with("Commit: forged")),
        "{out}"
    );
}
