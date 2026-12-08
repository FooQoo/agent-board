//! A temporary data area with a project bound to a small git repository, for the `spec read`
//! and `spec check` tests.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::common::run_cli;

pub fn git(repo: &Path, args: &[&str]) -> String {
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

pub fn write(root: &Path, path: &str, content: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, content).unwrap();
}

pub struct Fixture {
    _root: tempfile::TempDir,
    pub home: PathBuf,
    pub repo: PathBuf,
}

/// A project "Demo" bound to a new repository holding `files`, committed once.
pub fn fixture(files: &[(&str, &str)]) -> Fixture {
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

impl Fixture {
    /// `agboard --project Demo spec <args>`: exit code, standard output, standard error.
    pub fn spec(&self, args: &[&str]) -> (i32, String, String) {
        let mut all = vec!["--project", "Demo", "spec"];
        all.extend(args);
        run_cli(&self.home, &all)
    }

    /// The JSON of a successful `spec <args> --json`.
    pub fn json(&self, args: &[&str]) -> Value {
        let mut all = args.to_vec();
        all.push("--json");
        let (code, out, err) = self.spec(&all);
        assert_eq!(code, 0, "{all:?}: {err}");
        serde_json::from_str(&out).unwrap_or_else(|_| panic!("not JSON: {out}"))
    }

    /// The exit code and error code of a failing `spec <args>`.
    pub fn error(&self, args: &[&str]) -> (i32, String) {
        let mut all = vec!["--json", "--project", "Demo", "spec"];
        all.extend(args);
        let (code, _, err) = run_cli(&self.home, &all);
        assert_ne!(code, 0, "{all:?} unexpectedly succeeded");
        let value: Value = serde_json::from_str(&err).unwrap_or_else(|_| panic!("not JSON: {err}"));
        (code, value["error"]["code"].as_str().unwrap().to_string())
    }
}
