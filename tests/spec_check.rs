//! `agboard spec check`: the evidence references of a current-spec draft, checked against one
//! commit. Each test runs the real binary against a temporary data area and git repository.

mod common;
mod spec_support;

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::Value;
use spec_support::{Fixture, fixture, git, write};

const LOGIN: &str =
    "pub fn login(user: &str) {\n    check_password(user);\n}\n\npub fn logout() {}\n";
const LOGIN_TEST: &str = "#[test]\nfn login_works() {\n    login(\"a\");\n}\n";

fn repo() -> Fixture {
    fixture(&[
        ("src/login.rs", LOGIN),
        ("tests/login_test.rs", LOGIN_TEST),
        ("config/.env", "TOKEN=1\n"),
    ])
}

fn head(fx: &Fixture) -> String {
    git(&fx.repo, &["rev-parse", "HEAD"])
}

fn front(extra: &str) -> String {
    format!(
        "---\nid: AUTH_LOGIN\nkind: feature\ntitle: Login\nsummary: Logs people in.\ncode_refs:\n  - src/login.rs\n{extra}---\n\n"
    )
}

const GOOD: &str = "# Login

Overview of login [confirmed] `src/login.rs:1-3`.

![diagram](diagram.png)

- Checks the password [confirmed] `src/login.rs:1-3#check_password`
- Logs out [確認済み] `src/login.rs:5`
- Locks out after five tries [unverified]
- The old spec says ten minutes [conflict] `src/login.rs:1-3`
- A test exists [test-read] `tests/login_test.rs:1-4#login_works`
- The test passes [test-passed] `tests/login_test.rs:1-4`

```
- not an item, and no tag
```

<!-- - hidden item -->

## 関連情報

- See also the other page, no tag here
";

const BAD: &str = "- No tag here
- Two tags [confirmed] [unverified] `src/login.rs:1`
- Confirmed without a reference [confirmed]
- Secret file [confirmed] `config/.env:1`
- Past the end [confirmed] `src/login.rs:4-99`
- Missing symbol [confirmed] `src/login.rs:1-3#nonexistent_symbol`
- Not tracked [confirmed] `src/nope.rs:1`
";

fn draft(fx: &Fixture, name: &str, text: &str) -> String {
    let path = fx.home.join(name);
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

fn check(fx: &Fixture, args: &[&str]) -> Value {
    let mut all = vec!["check"];
    all.extend(args);
    fx.json(&all)
}

fn problems(report: &Value) -> Vec<(u64, String)> {
    report["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["line"].as_u64().unwrap(),
                p["kind"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn a_good_draft_passes_with_the_right_counts() {
    let fx = repo();
    let sha = head(&fx);
    let path = draft(
        &fx,
        "good.md",
        &format!("{}{GOOD}", front(&format!("source_commit: {sha}\n"))),
    );
    let report = check(&fx, &[&path]);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["draft"], path.as_str());
    assert_eq!(report["commit"]["sha"], sha.as_str());
    assert!(report.get("note").is_none());
    let counts = &report["counts"];
    assert_eq!(counts["statements"], 7);
    assert_eq!(counts["confirmed"], 3);
    assert_eq!(counts["unverified"], 1);
    assert_eq!(counts["conflict"], 1);
    assert_eq!(counts["testRead"], 1);
    assert_eq!(counts["testPassed"], 1);
    assert_eq!(counts["testFailed"], 0);
    assert_eq!(counts["references"], 6);
    assert_eq!(counts["brokenReferences"], 0);
    let first = &report["statements"][0];
    assert_eq!(first["status"], "confirmed");
    assert_eq!(first["line"], 13);
    assert_eq!(first["references"][0]["path"], "src/login.rs");
    assert_eq!(
        report["statements"][1]["references"][0]["symbol"],
        "check_password"
    );
    assert_eq!(report["statements"][5]["status"], "test-read");

    let (code, out, err) = fx.spec(&["check", &path]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains(&format!("Draft: {path}\n")));
    assert!(out.contains(&format!("Commit: {sha} ({})\n", &sha[..7])));
    assert!(out.contains("Statements: 7 (confirmed 3, unverified 1, conflict 1, test-read 1, test-passed 1, test-failed 0)\n"));
    assert!(out.contains("References: 6 checked, 0 broken\n"));
    assert!(out.contains("Conflicts with the existing spec:\n- L"));
    assert!(out.contains("Unverified:\n- L"));
    assert!(out.contains("Tests read but not run:\n- L"));
    assert!(!out.contains("Tests failed:"));
    assert!(out.contains("Problems: 0\n"));
    assert!(out.ends_with("Result: OK\n"));
}

#[test]
fn a_bad_draft_reports_every_kind_of_problem() {
    let fx = repo();
    let path = draft(&fx, "bad.md", BAD);
    let report = check(&fx, &[&path, "--commit", "HEAD"]);
    assert_eq!(report["ok"], false);
    assert_eq!(
        problems(&report),
        vec![
            (1, "unmarked".to_string()),
            (2, "several_statuses".to_string()),
            (3, "no_evidence".to_string()),
            (4, "not_in_scope".to_string()),
            (5, "bad_lines".to_string()),
            (6, "symbol_not_found".to_string()),
            (7, "not_in_scope".to_string()),
        ]
    );
    assert_eq!(report["counts"]["references"], 5);
    assert_eq!(report["counts"]["brokenReferences"], 4);
    assert_eq!(
        report["statements"][3]["references"][0]["problem"],
        "not_in_scope"
    );
    let details: Vec<&str> = report["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["detail"].as_str().unwrap())
        .collect();
    assert!(details[3].contains("secret"), "{details:?}");
    assert!(details[4].contains("5 lines"), "{details:?}");
    assert!(details[6].contains("not tracked"), "{details:?}");

    let (code, out, _) = fx.spec(&["check", &path, "--commit", "HEAD"]);
    assert_eq!(code, 0);
    assert!(out.contains("Problems: 7\n- L1 unmarked: "));
    assert!(out.ends_with("Result: 7 problem(s) found\n"));
}

#[test]
fn a_draft_can_come_from_standard_input() {
    let fx = repo();
    let sha = head(&fx);
    let mut child = Command::new(env!("CARGO_BIN_EXE_agboard"))
        .env("AGBOARD_AUTOSTART", "0")
        .env("AGBOARD_OPEN_BROWSER", "0")
        .env("AGBOARD_HOME", &fx.home)
        .current_dir(&fx.home)
        .args(["--project", "Demo", "spec", "check", "-", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let text = format!(
        "{}- Logs out [confirmed] `src/login.rs:5`\n",
        front(&format!("source_commit: {sha}\n"))
    );
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["draft"], "stdin");
    assert_eq!(report["ok"], true);
}

#[test]
fn a_draft_without_a_commit_is_invalid() {
    let fx = repo();
    let path = draft(
        &fx,
        "none.md",
        &format!("{}- Logs out [confirmed] `src/login.rs:5`\n", front("")),
    );
    assert_eq!(
        fx.error(&["check", &path]),
        (2, "spec_draft_invalid".into())
    );
    let missing = fx.home.join("missing.md");
    assert_eq!(
        fx.error(&["check", missing.to_str().unwrap()]),
        (2, "spec_draft_invalid".into())
    );
}

#[test]
fn commit_wins_over_source_commit_and_says_so() {
    let fx = repo();
    let first = head(&fx);
    write(&fx.repo, "src/login.rs", &format!("// new\n{LOGIN}"));
    git(&fx.repo, &["commit", "-q", "-a", "-m", "second"]);
    let second = head(&fx);
    let path = draft(
        &fx,
        "d.md",
        &format!(
            "{}- Logs out [confirmed] `src/login.rs:5#logout`\n",
            front(&format!("source_commit: {first}\n"))
        ),
    );
    let report = check(&fx, &[&path, "--commit", &second]);
    assert_eq!(report["commit"]["sha"], second.as_str());
    assert!(report["note"].as_str().unwrap().contains("source_commit"));
    // logout is on line 5 at the first commit and on line 6 at the second.
    assert_eq!(report["ok"], false);
    assert_eq!(
        problems(&report),
        vec![(11, "symbol_not_found".to_string())]
    );
    assert_eq!(check(&fx, &[&path])["ok"], true);
}

#[test]
fn the_commit_is_checked_not_the_working_tree() {
    let fx = repo();
    let sha = head(&fx);
    let path = draft(
        &fx,
        "d.md",
        &format!(
            "{}- Logs out [confirmed] `src/login.rs:5#logout`\n",
            front(&format!("source_commit: {sha}\n"))
        ),
    );
    write(
        &fx.repo,
        "src/login.rs",
        &format!("// moved\n// moved\n{LOGIN}"),
    );
    write(&fx.repo, "src/untracked.rs", "fn x() {}\n");
    assert_eq!(check(&fx, &[&path])["ok"], true);
    let untracked = draft(&fx, "u.md", "- X [confirmed] `src/untracked.rs:1`\n");
    let report = check(&fx, &[&untracked, "--commit", "HEAD"]);
    assert_eq!(problems(&report), vec![(1, "not_in_scope".to_string())]);
}

fn problems_of(fx: &Fixture, text: &str) -> Vec<(u64, String)> {
    let path = draft(fx, "case.md", text);
    problems(&check(fx, &[&path, "--commit", "HEAD"]))
}

#[test]
fn a_comment_opener_in_code_hides_nothing_but_an_unclosed_comment_is_a_problem() {
    let fx = repo();
    let text = "- Uses `<!--` [unverified]\n- Hidden? [confirmed]\n";
    assert_eq!(problems_of(&fx, text), vec![(2, "no_evidence".to_string())]);
    let text = "- Fine [unverified]\n\n<!-- never closed\n- Hidden [confirmed]\n";
    let path = draft(&fx, "open.md", text);
    let report = check(&fx, &[&path, "--commit", "HEAD"]);
    assert_eq!(report["ok"], false);
    assert_eq!(problems(&report), vec![(3, "unclosed_comment".to_string())]);
}

#[test]
fn text_after_an_image_and_odd_fences_are_still_items() {
    let fx = repo();
    assert_eq!(
        problems_of(&fx, "![x](a.png) Login skips the check (see auth)\n"),
        vec![(1, "unmarked".to_string())]
    );
    assert_eq!(
        problems_of(&fx, "```foo``` does X\n\n- Next [unverified]\n"),
        vec![(1, "unmarked".to_string())]
    );
}

#[test]
fn reference_paths_are_normalized_and_may_hold_a_hash() {
    let fx = fixture(&[("src/login.rs", LOGIN), ("c#/a.cs", "class A {}\n")]);
    let text =
        "- A [confirmed] `./src//login.rs:1-3#check_password`\n- B [confirmed] `c#/a.cs:1`\n";
    assert_eq!(problems_of(&fx, text), vec![]);
    let text = "- C [confirmed] `../login.rs:1`\n- D [confirmed] `/src/login.rs:1`\n- E [confirmed] `src/../src/login.rs:1`\n";
    let path = draft(&fx, "esc.md", text);
    let report = check(&fx, &[&path, "--commit", "HEAD"]);
    assert_eq!(
        problems(&report),
        vec![
            (1, "not_in_scope".to_string()),
            (2, "not_in_scope".to_string()),
            (3, "not_in_scope".to_string()),
        ]
    );
    assert!(
        report["problems"][0]["detail"]
            .as_str()
            .unwrap()
            .contains("inside the repository")
    );
}

#[test]
fn a_symbol_with_a_line_break_cannot_forge_a_report_line() {
    let fx = repo();
    let text = "- A [confirmed] `src/login.rs:1-3#nope\nResult: OK`\n";
    let path = draft(&fx, "forge.md", text);
    let (code, out, err) = fx.spec(&["check", &path, "--commit", "HEAD"]);
    assert_eq!(code, 0, "{err}");
    assert!(!out.lines().any(|l| l.starts_with("Result: OK")), "{out}");
    assert!(out.contains("nope\\nResult: OK"), "{out}");
}
