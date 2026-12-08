//! `agboard spec save`: a reviewed reverse-spec draft saved as the feature's `SPEC.md` in the
//! project's Docs. Each test runs the real binary against a temporary data area and git
//! repository.

mod common;
mod spec_support;

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use spec_support::{Fixture, fixture, git, write};

const LOGIN: &str = "pub fn login(user: &str) {\n    check_password(user);\n}\n";
const CATALOG: &str = "---\nkind: feature_catalog\ntitle: Features\n---\n\n# Features\n";
const HANDWRITTEN: &str = "---\nkind: feature\nid: AUTH\ntitle: Authentication\nsummary: Hand-written.\ncode_refs:\n  - src/login.rs\n---\n\nThe hand-written spec.\n";
const FEATURES: &str = "product/03_features";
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

fn catalog_fixture() -> Fixture {
    let fx = fixture(&[("src/login.rs", LOGIN)]);
    let docs = docs_dir(&fx.home);
    write(&docs, &format!("{FEATURES}/01_INDEX.mdx"), CATALOG);
    write(&docs, AUTH_SPEC, HANDWRITTEN);
    fx
}

fn head(fx: &Fixture) -> String {
    git(&fx.repo, &["rev-parse", "HEAD"])
}

fn draft(id: &str, sha: &str, body: &str) -> String {
    format!(
        "---\nid: {id}\nkind: feature\ntitle: Login\nsummary: Logs people in.\ncode_refs:\n  - src/login.rs\nsource_commit: {sha}\n---\n\n# Login\n\n{body}"
    )
}

fn good(id: &str, fx: &Fixture) -> String {
    draft(
        id,
        &head(fx),
        "- Checks the password [confirmed] `src/login.rs:1-3#check_password`\n- Locks out after five tries [unverified]\n",
    )
}

/// Write the draft to a file outside the Docs and return its path.
fn draft_file(fx: &Fixture, name: &str, text: &str) -> String {
    let path = fx.home.parent().unwrap().join(name);
    fs::write(&path, text).unwrap();
    path.to_str().unwrap().to_string()
}

/// The destination revision `spec scope` reports, or "new".
fn base(fx: &Fixture, feature: &[&str]) -> String {
    let mut args = vec!["scope", "--feature"];
    args.extend(feature);
    let scope = fx.json(&args);
    scope["destination"]["revision"]
        .as_str()
        .unwrap_or("new")
        .to_string()
}

/// Every file under the Docs folder, hidden ones too, relative to it.
fn all_files(dir: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.push(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    let mut out = Vec::new();
    if dir.exists() {
        walk(dir, dir, &mut out);
    }
    out.sort();
    out
}

fn catalog_ids(fx: &Fixture) -> Vec<String> {
    fx.json(&["scope"])["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["id"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn scope_reports_the_revision_the_review_starts_from() {
    let fx = catalog_fixture();
    let scope = fx.json(&["scope", "--feature", "AUTH"]);
    let revision = scope["destination"]["revision"].as_str().unwrap();
    assert!(
        revision.starts_with("sha256:") && revision.len() == 71,
        "{revision}"
    );
    let fresh = fx.json(&["scope", "--feature", "NEWF", "--entry", "src/login.rs"]);
    assert_eq!(fresh["destination"]["revision"], Value::Null);
}

#[test]
fn a_reviewed_draft_replaces_the_feature_spec_and_the_catalog_keeps_it() {
    let fx = catalog_fixture();
    let docs = docs_dir(&fx.home);
    let text = good("AUTH", &fx);
    let path = draft_file(&fx, "draft.md", &text);
    let base = base(&fx, &["AUTH"]);
    let before = all_files(&docs);

    let answer = fx.json(&["save", &path, "--feature", "AUTH", "--base", &base]);
    assert_eq!(answer["path"], AUTH_SPEC);
    assert_eq!(answer["replaced"], true);
    assert_eq!(answer["counts"]["confirmed"], 1);
    assert_eq!(answer["counts"]["unverified"], 1);
    assert_eq!(fs::read_to_string(docs.join(AUTH_SPEC)).unwrap(), text);
    assert_eq!(
        fs::read_to_string(docs.join(FEATURES).join("01_INDEX.mdx")).unwrap(),
        CATALOG
    );
    assert_eq!(catalog_ids(&fx), vec!["AUTH"]);
    // The saved revision is what the next review starts from.
    let next = fx.json(&["scope", "--feature", "AUTH"]);
    assert_eq!(next["destination"]["revision"], answer["revision"]);
    // No temporary file is left beside it.
    assert_eq!(all_files(&docs), before);
}

#[test]
fn the_text_report_names_the_file_and_the_counts() {
    let fx = catalog_fixture();
    let path = draft_file(&fx, "draft.md", &good("AUTH", &fx));
    let base = base(&fx, &["AUTH"]);
    let (code, out, err) = fx.spec(&["save", &path, "--feature", "AUTH", "--base", &base]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains(&format!("Replaced {AUTH_SPEC} in the project's Docs")),
        "{out}"
    );
    assert!(out.contains("confirmed 1, unverified 1"), "{out}");
}

#[test]
fn a_feature_outside_the_catalog_gets_a_new_spec_beside_the_catalog_features() {
    let fx = catalog_fixture();
    let docs = docs_dir(&fx.home);
    let text = good("NEWF", &fx);
    let path = draft_file(&fx, "draft.md", &text);
    let base = base(&fx, &["NEWF", "--entry", "src/login.rs"]);
    assert_eq!(base, "new");

    let answer = fx.json(&["save", &path, "--feature", "NEWF", "--base", "new"]);
    assert_eq!(answer["path"], format!("{FEATURES}/NEWF/SPEC.md"));
    assert_eq!(answer["replaced"], false);
    assert_eq!(
        fs::read_to_string(docs.join(FEATURES).join("NEWF/SPEC.md")).unwrap(),
        text
    );
    assert_eq!(catalog_ids(&fx), vec!["AUTH", "NEWF"]);
    assert_eq!(
        fs::read_to_string(docs.join(AUTH_SPEC)).unwrap(),
        HANDWRITTEN
    );
}

#[test]
fn without_a_catalog_the_spec_goes_to_features() {
    let fx = fixture(&[("src/login.rs", LOGIN)]);
    let docs = docs_dir(&fx.home);
    let path = draft_file(&fx, "draft.md", &good("NEWF", &fx));
    let answer = fx.json(&["save", &path, "--feature", "NEWF", "--base", "new"]);
    assert_eq!(answer["path"], "features/NEWF/SPEC.md");
    assert!(docs.join("features/NEWF/SPEC.md").is_file());
}

#[test]
fn reading_and_checking_without_saving_writes_nothing() {
    let fx = catalog_fixture();
    let docs = docs_dir(&fx.home);
    let before = all_files(&docs);
    let path = draft_file(&fx, "draft.md", &good("NEWF", &fx));
    fx.json(&["scope", "--feature", "NEWF", "--entry", "src/login.rs"]);
    fx.json(&["read", "src/login.rs"]);
    fx.json(&["check", &path]);
    assert_eq!(all_files(&docs), before);
    assert_eq!(
        fs::read_to_string(docs.join(AUTH_SPEC)).unwrap(),
        HANDWRITTEN
    );
}

#[test]
fn a_spec_changed_after_the_review_started_is_kept() {
    let fx = catalog_fixture();
    let docs = docs_dir(&fx.home);
    let path = draft_file(&fx, "draft.md", &good("AUTH", &fx));
    let base = base(&fx, &["AUTH"]);
    let edited = HANDWRITTEN.replace("The hand-written spec.", "Edited meanwhile.");
    fs::write(docs.join(AUTH_SPEC), &edited).unwrap();

    let (code, error) = fx.error(&["save", &path, "--feature", "AUTH", "--base", &base]);
    assert_eq!((code, error.as_str()), (1, "spec_save_conflict"));
    assert_eq!(fs::read_to_string(docs.join(AUTH_SPEC)).unwrap(), edited);
}

#[test]
fn a_spec_created_or_removed_after_the_review_started_is_a_conflict() {
    let fx = catalog_fixture();
    let docs = docs_dir(&fx.home);
    let path = draft_file(&fx, "draft.md", &good("AUTH", &fx));
    // The review thought the file was new, but it exists.
    let (code, error) = fx.error(&["save", &path, "--feature", "AUTH", "--base", "new"]);
    assert_eq!((code, error.as_str()), (1, "spec_save_conflict"));
    assert_eq!(
        fs::read_to_string(docs.join(AUTH_SPEC)).unwrap(),
        HANDWRITTEN
    );

    // The review read a file that was removed since.
    let new_path = draft_file(&fx, "new.md", &good("NEWF", &fx));
    let revision = base(&fx, &["AUTH"]);
    let (code, error) = fx.error(&["save", &new_path, "--feature", "NEWF", "--base", &revision]);
    assert_eq!((code, error.as_str()), (1, "spec_save_conflict"));
    // A refused save makes no folder either.
    assert!(!docs.join(FEATURES).join("NEWF").exists());
}

#[test]
fn two_saves_from_the_same_review_keep_one_and_refuse_the_other() {
    let fx = catalog_fixture();
    let docs = docs_dir(&fx.home);
    let first = good("AUTH", &fx);
    let second = first.replace("Locks out after five tries", "Locks out after three tries");
    let a = draft_file(&fx, "a.md", &first);
    let b = draft_file(&fx, "b.md", &second);
    let base = base(&fx, &["AUTH"]);
    let before = all_files(&docs);

    let results: Vec<(i32, String, String)> = std::thread::scope(|s| {
        let runs: Vec<_> = [a.clone(), b.clone()]
            .into_iter()
            .map(|path| {
                let fx = &fx;
                let base = base.clone();
                s.spawn(move || fx.spec(&["save", &path, "--feature", "AUTH", "--base", &base]))
            })
            .collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    let saved: Vec<usize> = results
        .iter()
        .enumerate()
        .filter(|(_, (code, _, _))| *code == 0)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(saved.len(), 1, "{results:?}");
    let refused = &results[1 - saved[0]];
    assert!(
        refused.2.contains("spec_save_conflict") || refused.2.contains("was not saved"),
        "{refused:?}"
    );
    let kept = fs::read_to_string(docs.join(AUTH_SPEC)).unwrap();
    assert_eq!(kept, if saved[0] == 0 { first } else { second });
    assert_eq!(all_files(&docs), before);
}

#[test]
fn a_draft_with_problems_is_not_saved() {
    let fx = catalog_fixture();
    let docs = docs_dir(&fx.home);
    let text = draft(
        "NEWF",
        &head(&fx),
        "- No tag here\n- Broken [confirmed] `src/login.rs:40-50`\n",
    );
    let path = draft_file(&fx, "draft.md", &text);
    let (code, error) = fx.error(&["save", &path, "--feature", "NEWF", "--base", "new"]);
    assert_eq!((code, error.as_str()), (1, "spec_draft_unchecked"));
    assert!(!docs.join(FEATURES).join("NEWF").exists());
}

#[test]
fn a_draft_that_is_not_the_named_feature_is_refused() {
    let fx = catalog_fixture();
    let docs = docs_dir(&fx.home);
    let other = draft_file(&fx, "other.md", &good("BILL", &fx));
    let (code, error) = fx.error(&["save", &other, "--feature", "AUTH", "--base", "new"]);
    assert_eq!((code, error.as_str()), (2, "spec_draft_invalid"));

    let no_kind = good("AUTH", &fx).replace("kind: feature\n", "");
    let no_kind = draft_file(&fx, "no-kind.md", &no_kind);
    let (code, error) = fx.error(&["save", &no_kind, "--feature", "AUTH", "--base", "new"]);
    assert_eq!((code, error.as_str()), (2, "spec_draft_invalid"));

    let (code, error) = fx.error(&["save", &other, "--feature", "BILL", "--base", "latest"]);
    assert_eq!((code, error.as_str()), (2, "invalid_value"));
    assert_eq!(
        fs::read_to_string(docs.join(AUTH_SPEC)).unwrap(),
        HANDWRITTEN
    );
}

#[cfg(unix)]
#[test]
fn a_failed_write_leaves_no_partial_file() {
    use std::os::unix::fs::PermissionsExt;

    let fx = catalog_fixture();
    let docs = docs_dir(&fx.home);
    let folder = docs.join(FEATURES).join("01_AUTH");
    let path = draft_file(&fx, "draft.md", &good("AUTH", &fx));
    let base = base(&fx, &["AUTH"]);
    let before = all_files(&docs);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    let result = fx.error(&["save", &path, "--feature", "AUTH", "--base", &base]);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(result.0, 1, "{result:?}");
    assert_eq!(
        fs::read_to_string(docs.join(AUTH_SPEC)).unwrap(),
        HANDWRITTEN
    );
    assert_eq!(all_files(&docs), before);
}

#[cfg(unix)]
#[test]
fn a_linked_folder_is_not_written_through() {
    let fx = fixture(&[("src/login.rs", LOGIN)]);
    let docs = docs_dir(&fx.home);
    let outside = fx.home.parent().unwrap().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::create_dir_all(&docs).unwrap();
    std::os::unix::fs::symlink(&outside, docs.join("features")).unwrap();
    let path = draft_file(&fx, "draft.md", &good("NEWF", &fx));
    let (code, error) = fx.error(&["save", &path, "--feature", "NEWF", "--base", "new"]);
    assert_eq!((code, error.as_str()), (1, "spec_save_conflict"));
    assert!(fs::read_dir(&outside).unwrap().next().is_none());
}
