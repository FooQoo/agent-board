//! The plugin's launcher (`plugins/agboard/scripts/agboard`) run with `sh`
//! against a release on disk: `AGBOARD_RELEASE_URL` points at a folder that
//! holds archives and a `SHA256SUMS` built here, as the latest GitHub Release
//! would, so no network is used. The launcher learns the version from the
//! archive names in `SHA256SUMS`. The program in the archives is a small
//! script that prints its version and what it was given.
#![cfg(unix)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Every archive the release publishes for a Unix system.
const TARGETS: [&str; 4] = [
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
];

fn launcher() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins/agboard/scripts")
}

fn sh(script: &str, dir: &Path) {
    let status = Command::new("sh")
        .arg("-c")
        .arg(script)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "{script}");
}

struct Release {
    _tmp: tempfile::TempDir,
    folder: PathBuf,
    stage: PathBuf,
    /// `XDG_DATA_HOME` of the runs: the programs go to `<it>/agboard`.
    data_home: PathBuf,
}

impl Release {
    /// The latest release is `9.9.9`, whose checksums match, or, with `tamper`, do not.
    fn new(tamper: bool) -> Release {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("release");
        let stage = tmp.path().join("stage");
        fs::create_dir_all(&folder).unwrap();
        fs::create_dir_all(&stage).unwrap();
        let release = Release {
            folder,
            stage,
            data_home: tmp.path().join("data home"),
            _tmp: tmp,
        };
        release.publish("9.9.9", tamper);
        release
    }

    /// Makes `version` the latest release: its archives, and a `SHA256SUMS` that lists only them.
    fn publish(&self, version: &str, tamper: bool) {
        let program = self.stage.join("agboard");
        fs::write(
            &program,
            format!("#!/bin/sh\necho \"fake agboard {version} $*\"\ncat\n"),
        )
        .unwrap();
        sh(&format!("chmod 755 '{}'", program.display()), &self.stage);
        let mut sums = String::new();
        for target in TARGETS {
            let name = format!("agboard-{version}-{target}.tar.gz");
            let status = Command::new("tar")
                .arg("-czf")
                .arg(self.folder.join(&name))
                .arg("-C")
                .arg(&self.stage)
                .arg("agboard")
                .status()
                .unwrap();
            assert!(status.success());
            let mut sum = sha256(&self.folder.join(&name));
            if tamper {
                sum = sum.replace(&sum[..1], if &sum[..1] == "0" { "1" } else { "0" });
            }
            sums.push_str(&format!("{sum}  {name}\n"));
        }
        fs::write(self.folder.join("SHA256SUMS"), sums).unwrap();
    }

    /// `HOME` of the runs, so that nothing reaches the real one.
    fn home(&self) -> PathBuf {
        self.data_home.join("home")
    }

    fn codex_home(&self) -> PathBuf {
        self.data_home.join("codex home")
    }

    fn rules(&self) -> PathBuf {
        self.codex_home().join("rules/agboard.rules")
    }

    fn shim(&self) -> PathBuf {
        self.programs().join("agboard")
    }

    fn programs(&self) -> PathBuf {
        self.data_home.join("agboard")
    }

    fn program(&self, version: &str) -> PathBuf {
        self.programs().join("bin").join(version).join("agboard")
    }

    /// Lets a day pass since the launcher looked for a newer release.
    fn a_day_later(&self) {
        sh("touch -t 200001010000 version", &self.programs());
    }

    /// Runs a script of the plugin with `stdin`. Exit code, stdout, stderr.
    fn run(&self, script: &str, args: &[&str], stdin: &str) -> (i32, String, String) {
        let mut child = Command::new("sh")
            .arg(launcher().join(script))
            .args(args)
            .env_remove("AGBOARD_BIN")
            .env("HOME", self.home())
            .env("CODEX_HOME", self.codex_home())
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
        // A script may end without reading its input.
        let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
        let output = child.wait_with_output().unwrap();
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    fn log(&self) -> String {
        fs::read_to_string(self.programs().join("fetch.log")).unwrap_or_default()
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
    assert!(!release.programs().exists(), "a hook downloads nothing");
}

#[test]
fn the_first_command_downloads_checks_and_runs_the_latest_release() {
    let release = Release::new(false);
    let (code, out, err) = release.run("agboard", &["progress", "--json"], "");
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "fake agboard 9.9.9 progress --json\n");
    assert!(release.program("9.9.9").is_file());
    assert_eq!(
        fs::read_to_string(release.programs().join("version")).unwrap(),
        "9.9.9\n"
    );
    assert!(!release.programs().join("fetching").exists());
    assert!(!release.programs().join("fetch.log").exists());
    // From then on a hook runs it too, with the payload on its input.
    let (code, out, _) = release.run("agboard", &["hook", "--agent", "claude"], "payload");
    assert_eq!(code, 0);
    assert_eq!(out, "fake agboard 9.9.9 hook --agent claude\npayload");
}

#[test]
fn the_launcher_names_itself_for_the_skill_text() {
    let release = Release::new(false);
    release.run("agboard", &["--version"], "");
    fs::write(
        release.program("9.9.9"),
        "#!/bin/sh\necho \"$AGBOARD_LAUNCHER\"\n",
    )
    .unwrap();
    let (_, out, _) = release.run("agboard", &["skills"], "");
    assert_eq!(out.trim(), launcher().join("agboard").display().to_string());
    // Once a session wrote the stable path, the skill text names that one.
    release.run("session-start", &["claude"], "");
    let (_, out, _) = release.run("agboard", &["skills"], "");
    assert_eq!(out.trim(), release.shim().display().to_string());
}

#[test]
fn a_session_writes_a_stable_path_that_runs_the_launcher() {
    let release = Release::new(false);
    release.run("session-start", &["claude"], "");
    let text = fs::read_to_string(release.shim()).unwrap();
    assert!(
        text.contains(&format!(
            "exec sh '{}'",
            launcher().join("agboard").display()
        )),
        "{text}"
    );
    let output = Command::new(release.shim())
        .arg("stop")
        .env_remove("AGBOARD_BIN")
        .env("HOME", release.home())
        .env("XDG_DATA_HOME", &release.data_home)
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "fake agboard 9.9.9 stop\n"
    );
    // Claude Code needs no rule.
    assert!(!release.codex_home().exists());
}

/// The rule Codex reads: `sh` with the stable path or with the plugin's launcher.
fn expected_rule(release: &Release) -> String {
    format!(
        "prefix_rule(pattern=[\"sh\", [\"{}\", \"{}\"]], decision=\"allow\")\n",
        release.shim().display(),
        launcher().join("agboard").display()
    )
}

#[test]
fn a_codex_session_lets_codex_run_the_launcher_without_asking() {
    let release = Release::new(false);
    let (code, _, err) = release.run("session-start", &["codex"], "");
    assert_eq!(code, 0, "{err}");
    let rule = fs::read_to_string(release.rules()).unwrap();
    assert!(
        rule.starts_with("# Written by the agboard plugin"),
        "{rule}"
    );
    assert!(rule.ends_with(&expected_rule(&release)), "{rule}");
    // Another session leaves it as it is.
    sh(
        "touch -t 200001010000 'codex home/rules/agboard.rules'",
        &release.data_home,
    );
    release.run("session-start", &["codex"], "");
    let modified = fs::metadata(release.rules()).unwrap().modified().unwrap();
    assert!(modified.elapsed().unwrap().as_secs() > 3600, "rewritten");
}

#[test]
fn a_rule_file_of_the_user_is_kept_and_one_of_setup_is_replaced() {
    let release = Release::new(false);
    fs::create_dir_all(release.rules().parent().unwrap()).unwrap();
    let own = "# my rules\nprefix_rule(pattern=[\"agboard\"], decision=\"prompt\")\n";
    fs::write(release.rules(), own).unwrap();
    release.run("session-start", &["codex"], "");
    assert_eq!(fs::read_to_string(release.rules()).unwrap(), own);

    fs::write(
        release.rules(),
        "# Written by agboard setup: lets Codex run agboard without asking each time.\nprefix_rule(pattern=[\"agboard\"], decision=\"allow\")\n",
    )
    .unwrap();
    release.run("session-start", &["codex"], "");
    let rule = fs::read_to_string(release.rules()).unwrap();
    assert!(rule.ends_with(&expected_rule(&release)), "{rule}");
}

#[test]
fn a_download_that_does_not_match_its_checksum_is_refused() {
    let release = Release::new(true);
    let (code, out, err) = release.run("agboard", &["progress"], "");
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert!(err.contains("does not match its checksum"), "{err}");
    assert!(!release.program("9.9.9").exists());
    assert!(!release.programs().join("version").exists());
    assert!(!release.programs().join("fetching").exists());
    assert!(
        release.log().contains("does not match its checksum"),
        "{}",
        release.log()
    );
}

#[test]
fn session_start_downloads_in_the_background_and_waits_after_a_failure() {
    let release = Release::new(false);
    let (code, out, err) = release.run("session-start", &["claude"], "{}");
    // The Lamp hook of the fake program runs after the download.
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "fake agboard 9.9.9 lamp hook --agent claude\n{}");
    assert!(release.program("9.9.9").is_file());

    let broken = Release::new(true);
    let (code, out, _) = broken.run("session-start", &["codex"], "{}");
    assert_eq!(
        (code, out.as_str()),
        (0, ""),
        "a failed download stays silent"
    );
    let log = broken.programs().join("fetch.log");
    assert!(log.is_file());
    // A failure is not tried again on the next session start.
    fs::write(&log, "earlier failure\n").unwrap();
    broken.run("session-start", &["codex"], "{}");
    assert_eq!(fs::read_to_string(&log).unwrap(), "earlier failure\n");
}

#[test]
fn a_new_session_moves_to_a_newer_release_once_a_day() {
    let release = Release::new(false);
    let session = || release.run("session-start", &["claude"], "").1;
    assert_eq!(session(), "fake agboard 9.9.9 lamp hook --agent claude\n");
    release.publish("10.0.0", false);
    // Within a day nothing looks for it.
    assert_eq!(session(), "fake agboard 9.9.9 lamp hook --agent claude\n");
    release.a_day_later();
    // Only a new session looks; commands and the other hooks stay quick.
    assert_eq!(
        release.run("agboard", &["stop"], "").1,
        "fake agboard 9.9.9 stop\n"
    );
    assert_eq!(session(), "fake agboard 10.0.0 lamp hook --agent claude\n");
    assert_eq!(
        release.run("agboard", &["stop"], "").1,
        "fake agboard 10.0.0 stop\n"
    );
    // The earlier version stays: a board may still run from it.
    assert!(release.program("9.9.9").is_file());
}

#[test]
fn a_check_that_finds_the_same_release_waits_another_day() {
    let release = Release::new(false);
    release.run("agboard", &["--version"], "");
    release.a_day_later();
    // The installed program of that version is kept; nothing is downloaded again.
    fs::write(release.program("9.9.9"), "#!/bin/sh\necho kept\n").unwrap();
    assert_eq!(release.run("session-start", &["claude"], "").1, "kept\n");
    let found = fs::metadata(release.programs().join("version"))
        .unwrap()
        .modified()
        .unwrap();
    assert!(
        found.elapsed().unwrap().as_secs() < 3600,
        "the check was not recorded"
    );
}

#[test]
fn a_newer_release_that_cannot_be_used_changes_nothing() {
    let release = Release::new(false);
    release.run("agboard", &["--version"], "");
    release.publish("10.0.0", true);
    release.a_day_later();
    let (code, out, _) = release.run("session-start", &["claude"], "");
    assert_eq!(code, 0);
    assert_eq!(out, "fake agboard 9.9.9 lamp hook --agent claude\n");
    assert!(release.log().contains("does not match its checksum"));
    assert!(!release.programs().join("bin/10.0.0").exists());
    assert!(!release.programs().join("fetching").exists());
    assert_eq!(
        fs::read_to_string(release.programs().join("version")).unwrap(),
        "9.9.9\n"
    );
}

#[test]
fn versions_older_than_two_weeks_are_deleted_after_a_check() {
    let release = Release::new(false);
    let old = release.programs().join("bin/1.0.0");
    fs::create_dir_all(&old).unwrap();
    sh("touch -t 200001010000 bin/1.0.0", &release.programs());
    release.run("agboard", &["--version"], "");
    assert!(!old.exists());
    assert!(release.program("9.9.9").is_file());
}

#[test]
fn a_development_build_is_never_replaced() {
    let release = Release::new(false);
    let build = release.stage.join("build");
    fs::write(&build, "#!/bin/sh\necho \"my build $*\"\n").unwrap();
    sh(&format!("chmod 755 '{}'", build.display()), &release.stage);
    let output = Command::new("sh")
        .arg(launcher().join("session-start"))
        .arg("codex")
        .env("AGBOARD_BIN", &build)
        .env("HOME", release.home())
        .env("CODEX_HOME", release.codex_home())
        .env("XDG_DATA_HOME", &release.data_home)
        .env(
            "AGBOARD_RELEASE_URL",
            format!("file://{}", release.folder.display()),
        )
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "my build lamp hook --agent codex\n"
    );
    assert!(
        !release.programs().join("bin").exists(),
        "nothing was fetched"
    );
}

#[test]
fn a_release_without_a_build_for_this_computer_says_so() {
    let release = Release::new(false);
    fs::write(
        release.folder.join("SHA256SUMS"),
        format!(
            "{}  agboard-9.9.9-riscv64-unknown-linux-gnu.tar.gz\n",
            "0".repeat(64)
        ),
    )
    .unwrap();
    let (code, _, err) = release.run("agboard", &["progress"], "");
    assert_eq!(code, 1);
    assert!(err.contains("has no build for this computer"), "{err}");
}

#[test]
fn a_release_whose_version_cannot_be_read_is_not_used() {
    let release = Release::new(false);
    let sums = fs::read_to_string(release.folder.join("SHA256SUMS")).unwrap();
    fs::write(
        release.folder.join("SHA256SUMS"),
        sums.replace("agboard-9.9.9-", "agboard-../9.9.9-"),
    )
    .unwrap();
    let (code, _, err) = release.run("agboard", &["progress"], "");
    assert_eq!(code, 1);
    assert!(err.contains("cannot be read"), "{err}");
    assert!(!release.programs().join("bin/9.9.9").exists());
}
