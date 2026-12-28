//! The plugin's launcher (`plugins/agboard/scripts/agboard`) run with `sh`
//! against a release on disk: `AGBOARD_RELEASE_URL` points at a folder that
//! holds archives and a `SHA256SUMS` built here, so no network is used. The
//! program in the archives is a small script that prints what it was given.
#![cfg(unix)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Every archive the release publishes for a Unix system.
const TARGETS: [&str; 3] = [
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-unknown-linux-gnu",
];

fn launcher() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins/agboard/scripts")
}

struct Release {
    _tmp: tempfile::TempDir,
    folder: PathBuf,
    /// `XDG_DATA_HOME` of the runs: the programs go to `<it>/agboard`.
    data_home: PathBuf,
}

impl Release {
    /// A release of this version whose checksums match, or, with `tamper`, do not.
    fn new(tamper: bool) -> Release {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("release");
        let stage = tmp.path().join("stage");
        fs::create_dir_all(&folder).unwrap();
        fs::create_dir_all(&stage).unwrap();
        let program = stage.join("agboard");
        fs::write(&program, "#!/bin/sh\necho \"fake agboard $*\"\ncat\n").unwrap();
        let status = Command::new("chmod")
            .arg("755")
            .arg(&program)
            .status()
            .unwrap();
        assert!(status.success());
        let mut sums = String::new();
        for target in TARGETS {
            let name = format!("agboard-{VERSION}-{target}.tar.gz");
            let status = Command::new("tar")
                .arg("-czf")
                .arg(folder.join(&name))
                .arg("-C")
                .arg(&stage)
                .arg("agboard")
                .status()
                .unwrap();
            assert!(status.success());
            let mut sum = sha256(&folder.join(&name));
            if tamper {
                sum = sum.replace(&sum[..1], if &sum[..1] == "0" { "1" } else { "0" });
            }
            sums.push_str(&format!("{sum}  {name}\n"));
        }
        fs::write(folder.join("SHA256SUMS"), sums).unwrap();
        let data_home = tmp.path().join("data home");
        Release {
            _tmp: tmp,
            folder,
            data_home,
        }
    }

    fn program(&self) -> PathBuf {
        self.data_home
            .join("agboard/bin")
            .join(VERSION)
            .join("agboard")
    }

    /// Runs a script of the plugin with `stdin`. Exit code, stdout, stderr.
    fn run(&self, script: &str, args: &[&str], stdin: &str) -> (i32, String, String) {
        let mut child = Command::new("sh")
            .arg(launcher().join(script))
            .args(args)
            .env_remove("AGBOARD_BIN")
            .env("XDG_DATA_HOME", &self.data_home)
            .env(
                "AGBOARD_RELEASE_URL",
                format!("file://{}", self.folder.display()),
            )
            .env("AGBOARD_HOME", self.data_home.join("board"))
            .env("AGBOARD_AUTOSTART", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }
}

fn sha256(path: &Path) -> String {
    let output = Command::new("sh")
        .arg("-c")
        .arg("if command -v sha256sum >/dev/null; then sha256sum \"$1\"; else shasum -a 256 \"$1\"; fi")
        .arg("sh")
        .arg(path)
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap()[..64].to_string()
}

#[test]
fn a_hook_before_the_download_does_nothing_and_succeeds() {
    let release = Release::new(false);
    for args in [
        &["hook", "--agent", "claude"][..],
        &["lamp", "hook", "--agent", "codex"],
    ] {
        let (code, out, err) = release.run("agboard", args, "{\"cwd\":\"/\"}");
        assert_eq!((code, out.as_str(), err.as_str()), (0, "", ""), "{args:?}");
    }
    assert!(
        !release.data_home.join("agboard").exists(),
        "a hook downloads nothing"
    );
}

#[test]
fn the_first_command_downloads_checks_and_runs_the_program() {
    let release = Release::new(false);
    let (code, out, err) = release.run("agboard", &["progress", "--json"], "");
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "fake agboard progress --json\n");
    assert!(release.program().is_file());
    assert!(!release.data_home.join("agboard/fetching").exists());
    assert!(!release.data_home.join("agboard/fetch.log").exists());
    // From then on a hook runs it too, with the payload on its input.
    let (code, out, _) = release.run("agboard", &["hook", "--agent", "claude"], "payload");
    assert_eq!(code, 0);
    assert_eq!(out, "fake agboard hook --agent claude\npayload");
}

#[test]
fn the_launcher_names_itself_for_the_skill_text() {
    let release = Release::new(false);
    fs::create_dir_all(release.program().parent().unwrap()).unwrap();
    fs::write(release.program(), "#!/bin/sh\necho \"$AGBOARD_LAUNCHER\"\n").unwrap();
    Command::new("chmod")
        .arg("755")
        .arg(release.program())
        .status()
        .unwrap();
    let (_, out, _) = release.run("agboard", &["skills"], "");
    assert_eq!(out.trim(), launcher().join("agboard").display().to_string());
}

#[test]
fn a_download_that_does_not_match_its_checksum_is_refused() {
    let release = Release::new(true);
    let (code, out, err) = release.run("agboard", &["progress"], "");
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert!(err.contains("does not match its checksum"), "{err}");
    assert!(!release.program().exists());
    assert!(!release.data_home.join("agboard/fetching").exists());
    let log = fs::read_to_string(release.data_home.join("agboard/fetch.log")).unwrap();
    assert!(log.contains("does not match its checksum"), "{log}");
}

#[test]
fn session_start_downloads_in_the_background_and_waits_after_a_failure() {
    let release = Release::new(false);
    let (code, out, err) = release.run("session-start", &["claude"], "{}");
    // The Lamp hook of the fake program runs after the download.
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "fake agboard lamp hook --agent claude\n{}");
    assert!(release.program().is_file());

    let broken = Release::new(true);
    let (code, out, _) = broken.run("session-start", &["codex"], "{}");
    assert_eq!(
        (code, out.as_str()),
        (0, ""),
        "a failed download stays silent"
    );
    let log = broken.data_home.join("agboard/fetch.log");
    assert!(log.is_file());
    // A failure is not tried again on the next session start.
    fs::write(&log, "earlier failure\n").unwrap();
    broken.run("session-start", &["codex"], "{}");
    assert_eq!(fs::read_to_string(&log).unwrap(), "earlier failure\n");
}

#[test]
fn a_release_without_a_build_for_this_computer_says_so() {
    let release = Release::new(false);
    fs::write(release.folder.join("SHA256SUMS"), "").unwrap();
    let (code, _, err) = release.run("agboard", &["progress"], "");
    assert_eq!(code, 1);
    assert!(err.contains("has no build for this computer"), "{err}");
}
