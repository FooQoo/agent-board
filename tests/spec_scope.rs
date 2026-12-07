//! `agboard spec scope`: what a current-spec job would cover. Each test runs the real binary
//! against a temporary data area and a small git repository made in a temporary folder.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::run_cli;
use serde_json::Value;

fn git(repo: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=tester@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

fn write(root: &Path, path: &str, content: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, content).unwrap();
}

struct Fixture {
    _root: tempfile::TempDir,
    home: PathBuf,
    repo: PathBuf,
}

/// A project "Demo" bound to a new repository holding `files`, committed once.
fn fixture(files: &[(&str, &str)]) -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let repo = root.path().join("repo");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&repo).unwrap();
    let repo = repo.canonicalize().unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    for (path, content) in files {
        write(&repo, path, content);
    }
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "first"]);
    let (code, _, err) = run_cli(
        &home,
        &[
            "project",
            "create",
            "Demo",
            "--folder",
            repo.to_str().unwrap(),
        ],
    );
    assert_eq!(code, 0, "{err}");
    Fixture {
        _root: root,
        home,
        repo,
    }
}

fn docs_dir(home: &Path) -> PathBuf {
    let project = fs::read_dir(home.join("shared/projects"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    project.join("docs")
}

fn scope(fx: &Fixture, args: &[&str]) -> Value {
    let mut all = vec!["--project", "Demo", "spec", "scope"];
    all.extend(args);
    all.push("--json");
    let (code, out, err) = run_cli(&fx.home, &all);
    assert_eq!(code, 0, "{all:?}: {err}");
    serde_json::from_str(&out).unwrap_or_else(|_| panic!("not JSON: {out}"))
}

fn scope_error(fx: &Fixture, args: &[&str]) -> (i32, String) {
    let mut all = vec!["--json", "--project", "Demo", "spec", "scope"];
    all.extend(args);
    let (code, _, err) = run_cli(&fx.home, &all);
    assert_ne!(code, 0, "{all:?} unexpectedly succeeded");
    let value: Value = serde_json::from_str(&err).unwrap_or_else(|_| panic!("not JSON: {err}"));
    (code, value["error"]["code"].as_str().unwrap().to_string())
}

fn paths(value: &Value, key: &str) -> Vec<String> {
    value[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect()
}

fn reason_of(value: &Value, path: &str) -> String {
    value["excluded"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == path)
        .unwrap_or_else(|| panic!("{path} is not excluded"))["reason"]
        .as_str()
        .unwrap()
        .to_string()
}

const CATALOG: &str = "---\nkind: feature_catalog\ntitle: Features\n---\n\n# Features\n";

fn spec(id: &str, title: &str, refs: &[&str]) -> String {
    let refs: String = refs.iter().map(|r| format!("  - {r}\n")).collect();
    format!(
        "---\nkind: feature\nid: {id}\ntitle: {title}\nsummary: The {title} feature.\ncode_refs:\n{refs}---\n\nBody.\n"
    )
}

fn catalog_fixture() -> Fixture {
    let fx = fixture(&[
        ("src/auth/login.rs", "fn login() {}\n"),
        ("src/auth/session.rs", "fn session() {}\n"),
        ("src/billing.rs", "fn bill() {}\n"),
        ("README.md", "# Demo\n"),
    ]);
    let docs = docs_dir(&fx.home);
    write(&docs, "product/03_features/01_INDEX.mdx", CATALOG);
    write(
        &docs,
        "product/03_features/01_AUTH/SPEC.md",
        &spec("AUTH", "Authentication", &["src/auth", "src/missing.rs"]),
    );
    write(
        &docs,
        "product/03_features/02_BILL/SPEC.md",
        &spec("BILL", "Billing", &["src/billing.rs"]),
    );
    write(&docs, "product/03_features/NOTES.md", "# Not a feature\n");
    fx
}

#[test]
fn without_a_feature_the_catalog_features_are_listed() {
    let fx = catalog_fixture();
    let out = scope(&fx, &[]);
    assert_eq!(out["mode"], "list");
    assert_eq!(out["catalog"], "product/03_features/01_INDEX.mdx");
    let ids: Vec<&str> = out["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["AUTH", "BILL"]);
    assert_eq!(out["features"][0]["title"], "Authentication");
    assert_eq!(out["features"][0]["summary"], "The Authentication feature.");

    let (code, human, err) = run_cli(&fx.home, &["--project", "Demo", "spec", "scope"]);
    assert_eq!(code, 0, "{err}");
    assert!(human.contains("- AUTH: Authentication"), "{human}");
}

#[test]
fn a_catalog_feature_uses_its_code_refs_and_its_spec_file() {
    let fx = catalog_fixture();
    let out = scope(&fx, &["--feature", "AUTH"]);
    assert_eq!(out["mode"], "scope");
    assert_eq!(out["feature"]["source"], "catalog");
    assert_eq!(out["feature"]["title"], "Authentication");
    assert_eq!(out["catalog"], "product/03_features/01_INDEX.mdx");
    assert_eq!(out["entries"].as_array().unwrap().len(), 1);
    assert_eq!(out["entries"][0]["path"], "src/auth");
    assert_eq!(out["entries"][0]["includedFiles"], 2);
    assert_eq!(out["warnings"][0]["path"], "src/missing.rs");
    assert!(
        out["warnings"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("not found")
    );
    assert_eq!(
        out["destination"]["path"],
        "product/03_features/01_AUTH/SPEC.md"
    );
    assert_eq!(out["destination"]["exists"], true);

    // `--entry` replaces the code references.
    let out = scope(&fx, &["--feature", "AUTH", "--entry", "src/billing.rs"]);
    assert_eq!(out["entries"][0]["path"], "src/billing.rs");
    assert!(out["warnings"].as_array().unwrap().is_empty());

    let (code, human, _) = run_cli(
        &fx.home,
        &["--project", "Demo", "spec", "scope", "--feature", "AUTH"],
    );
    assert_eq!(code, 0);
    assert!(human.contains("will be overwritten"), "{human}");
    assert!(human.contains("NOT part of the scope") || human.contains("Uncommitted changes: none"));
}

#[test]
fn a_catalog_feature_whose_entries_are_all_missing_is_an_error() {
    let fx = catalog_fixture();
    let (code, error) = scope_error(&fx, &["--feature", "AUTH", "--entry", "nowhere"]);
    assert_eq!((code, error.as_str()), (1, "spec_entry_not_found"));
}

#[test]
fn a_feature_outside_the_catalog_is_manual_and_lands_beside_the_catalog() {
    let fx = catalog_fixture();
    let out = scope(
        &fx,
        &[
            "--feature",
            "EXTRA_THING",
            "--entry",
            "src/billing.rs",
            "--title",
            "Extra",
        ],
    );
    assert_eq!(out["feature"]["source"], "manual");
    assert_eq!(out["feature"]["title"], "Extra");
    assert_eq!(
        out["destination"]["path"],
        "product/03_features/EXTRA_THING/SPEC.md"
    );
    assert_eq!(out["destination"]["exists"], false);
}

#[test]
fn without_a_catalog_a_feature_needs_an_entry_and_a_valid_id() {
    let fx = fixture(&[("src/main.rs", "fn main() {}\n"), ("src/lib.rs", "\n")]);
    let out = scope(&fx, &[]);
    assert_eq!(out["mode"], "list");
    assert!(out["catalog"].is_null());
    assert!(out["features"].as_array().unwrap().is_empty());
    let (_, human, _) = run_cli(&fx.home, &["--project", "Demo", "spec", "scope"]);
    assert!(human.contains("no Feature Catalog"), "{human}");
    assert!(human.contains("--feature ID --entry PATH"), "{human}");

    let (code, error) = scope_error(&fx, &["--feature", "MAIN"]);
    assert_eq!((code, error.as_str()), (2, "spec_entry_required"));
    let (code, error) = scope_error(&fx, &["--feature", "main", "--entry", "src"]);
    assert_eq!((code, error.as_str()), (2, "spec_feature_invalid"));
    let (_, error) = scope_error(&fx, &["--feature", "MAIN", "--entry", "src/nope.rs"]);
    assert_eq!(error, "spec_entry_not_found");
    let (code, _) = scope_error(&fx, &["--feature", "MAIN", "--entry", "../outside"]);
    assert_eq!(code, 2);

    let out = scope(&fx, &["--feature", "MAIN", "--entry", "src/main.rs"]);
    assert_eq!(out["feature"]["title"], "MAIN");
    assert_eq!(out["feature"]["source"], "manual");
    assert!(out["catalog"].is_null());
    assert_eq!(out["destination"]["path"], "features/MAIN/SPEC.md");
    assert_eq!(out["destination"]["exists"], false);

    write(&docs_dir(&fx.home), "features/MAIN/SPEC.md", "old\n");
    let out = scope(&fx, &["--feature", "MAIN", "--entry", "src/main.rs"]);
    assert_eq!(out["destination"]["exists"], true);

    // A missing entry among several is an error in manual mode.
    let (_, error) = scope_error(
        &fx,
        &[
            "--feature",
            "MAIN",
            "--entry",
            "src/main.rs",
            "--entry",
            "gone",
        ],
    );
    assert_eq!(error, "spec_entry_not_found");
}

#[cfg(unix)]
#[test]
fn every_tracked_file_is_included_or_excluded_with_a_reason() {
    let fx = fixture(&[]);
    let repo = &fx.repo;
    write(repo, "src/main.rs", "fn main() {}\n");
    write(repo, "src/session_secret.rs", "pub const X: u8 = 1;\n");
    write(repo, ".env", "TOKEN=1\n");
    write(repo, ".env.example", "TOKEN=\n");
    write(repo, "id_rsa", "key\n");
    write(repo, "config/credentials.json", "{}\n");
    write(repo, "node_modules/x/index.js", "x\n");
    write(repo, "Cargo.lock", "# lock\n");
    write(repo, "dist/app.js", "x\n");
    write(repo, "app.min.js", "x\n");
    write(repo, "logo.png", "not really a png\n");
    write(repo, "big.txt", &"a".repeat(1024 * 1024 + 1));
    std::os::unix::fs::symlink("src/main.rs", repo.join("link.rs")).unwrap();
    git(repo, &["add", "-A", "-f"]);
    git(repo, &["commit", "-q", "-m", "files"]);

    let out = scope(&fx, &["--feature", "X", "--entry", "src/main.rs"]);
    let included = paths(&out, "included");
    for path in ["src/main.rs", "src/session_secret.rs", ".env.example"] {
        assert!(included.contains(&path.to_string()), "{path}: {included:?}");
    }
    for (path, reason) in [
        ("link.rs", "symlink"),
        (".env", "secret"),
        ("id_rsa", "secret"),
        ("config/credentials.json", "secret"),
        ("node_modules/x/index.js", "dependency"),
        ("Cargo.lock", "dependency"),
        ("dist/app.js", "generated"),
        ("app.min.js", "generated"),
        ("logo.png", "binary"),
        ("big.txt", "too_large"),
    ] {
        assert_eq!(reason_of(&out, path), reason, "{path}");
        assert!(!included.contains(&path.to_string()), "{path}");
    }
    assert!(out["included"][0]["size"].is_number());

    let (_, human, _) = run_cli(
        &fx.home,
        &[
            "--project",
            "Demo",
            "spec",
            "scope",
            "--feature",
            "X",
            "--entry",
            "src/main.rs",
        ],
    );
    assert!(human.contains("- secret: 3"), "{human}");
    assert!(human.contains("Nothing was read"), "{human}");

    // An entry that holds only excluded files counts as missing, with the reason.
    let (_, error) = scope_error(&fx, &["--feature", "X", "--entry", "dist"]);
    assert_eq!(error, "spec_entry_not_found");
}

#[test]
fn uncommitted_changes_are_reported_and_never_part_of_the_scope() {
    let fx = fixture(&[("src/a.rs", "fn a() {}\n")]);
    let before = scope(&fx, &["--feature", "A", "--entry", "src"]);
    assert_eq!(before["uncommittedChanges"], 0);

    write(&fx.repo, "src/a.rs", "fn a() { changed }\n");
    write(&fx.repo, "src/untracked.rs", "fn u() {}\n");
    let after = scope(&fx, &["--feature", "A", "--entry", "src"]);
    assert_eq!(after["uncommittedChanges"], 2);
    assert_eq!(after["included"], before["included"]);
    assert_eq!(after["commit"]["sha"], before["commit"]["sha"]);
    assert_eq!(paths(&after, "included"), ["src/a.rs"]);

    let (_, human, _) = run_cli(
        &fx.home,
        &[
            "--project",
            "Demo",
            "spec",
            "scope",
            "--feature",
            "A",
            "--entry",
            "src",
        ],
    );
    assert!(human.contains("2 path(s)"), "{human}");
    assert!(human.contains("NOT part of the scope"), "{human}");
    // The command wrote nothing into the repository.
    assert_eq!(git(&fx.repo, &["status", "--porcelain"]).lines().count(), 2);
}

#[test]
fn commit_names_a_tag_or_an_older_commit() {
    let fx = fixture(&[("src/a.rs", "fn a() {}\n")]);
    let first = git(&fx.repo, &["rev-parse", "HEAD"]);
    git(&fx.repo, &["tag", "v1"]);
    write(&fx.repo, "src/b.rs", "fn b() {}\n");
    git(&fx.repo, &["add", "-A"]);
    git(&fx.repo, &["commit", "-q", "-m", "second"]);
    let second = git(&fx.repo, &["rev-parse", "HEAD"]);

    let head = scope(&fx, &["--feature", "A", "--entry", "src"]);
    assert_eq!(head["commit"]["sha"], second.as_str());
    assert_eq!(head["commit"]["shortSha"], &second[..7]);
    assert_eq!(paths(&head, "included"), ["src/a.rs", "src/b.rs"]);

    let tagged = scope(&fx, &["--feature", "A", "--entry", "src", "--commit", "v1"]);
    assert_eq!(tagged["commit"]["sha"], first.as_str());
    assert_eq!(tagged["commit"]["requested"], "v1");
    assert_eq!(paths(&tagged, "included"), ["src/a.rs"]);

    let older = scope(
        &fx,
        &["--feature", "A", "--entry", "src", "--commit", "HEAD~1"],
    );
    assert_eq!(older["commit"]["sha"], first.as_str());

    for bad in ["no-such-rev", "--exec=evil"] {
        let (code, error) = scope_error(
            &fx,
            &[
                "--feature",
                "A",
                "--entry",
                "src",
                &format!("--commit={bad}"),
            ],
        );
        assert_eq!(
            (code, error.as_str()),
            (1, "spec_commit_not_found"),
            "{bad}"
        );
    }
}

#[test]
fn the_folder_must_be_bound_and_inside_a_repository() {
    let fx = fixture(&[("src/a.rs", "fn a() {}\n")]);
    let other = tempfile::tempdir().unwrap();
    let (_, error) = scope_error(
        &fx,
        &[
            "--feature",
            "A",
            "--entry",
            "src",
            "--folder",
            other.path().to_str().unwrap(),
        ],
    );
    assert_eq!(error, "spec_folder_not_bound");
    let out = scope(
        &fx,
        &[
            "--feature",
            "A",
            "--entry",
            "src",
            "--folder",
            fx.repo.to_str().unwrap(),
        ],
    );
    assert_eq!(out["repositoryRoot"], fx.repo.to_str().unwrap());

    // A bound folder that is not a repository.
    let plain = tempfile::tempdir().unwrap();
    let plain_path = plain.path().canonicalize().unwrap();
    let (code, _, err) = run_cli(
        &fx.home,
        &[
            "project",
            "create",
            "Plain",
            "--folder",
            plain_path.to_str().unwrap(),
        ],
    );
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = run_cli(
        &fx.home,
        &[
            "--json",
            "--project",
            "Plain",
            "spec",
            "scope",
            "--feature",
            "A",
            "--entry",
            "src",
        ],
    );
    assert_ne!(code, 0);
    assert!(err.contains("spec_not_a_repository"), "{err}");
}
