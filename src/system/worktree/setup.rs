//! Preparing a new worktree: seeding ignored folders from the main checkout, then running the
//! project's setup command once. Both run on the caller's thread with a time limit, so call
//! them from a blocking task.

use std::io::Read;
use std::path::{Component, Path};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::seed_note::SeedNote;
use crate::foundation::lang::Lang;
use crate::foundation::process;

/// The most of a setup command's output that is kept: its end, where the failure is.
const OUTPUT_KEEP: usize = 16 * 1024;
pub(super) const SEED_TIMEOUT: Duration = Duration::from_secs(300);
/// How the output of a command that could not start begins.
const NOT_STARTED: &str = "The setup command could not start: ";

/// How a setup command ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupOutcome {
    /// The exit code; `None` when the command was killed or could not start.
    pub exit: Option<i32>,
    pub timed_out: bool,
    /// The end of what the command wrote to standard output and standard error.
    pub output: String,
}

impl SetupOutcome {
    pub fn succeeded(&self) -> bool {
        self.exit == Some(0) && !self.timed_out
    }
}

/// Runs `command` in `dir` with `sh -c` (`cmd /C` on Windows), killing its whole process group
/// (its job on Windows) at `timeout`. A command that cannot start is reported in `lang`.
pub fn run_setup(dir: &Path, command: &str, timeout: Duration, lang: Lang) -> SetupOutcome {
    let mut outcome = run_shell(dir, &merge_errors(command), timeout, OUTPUT_KEEP);
    if lang == Lang::Ja
        && outcome.exit.is_none()
        && !outcome.timed_out
        && let Some(why) = outcome.output.strip_prefix(NOT_STARTED)
    {
        outcome.output = format!("セットアップのコマンドを開始できませんでした: {why}");
    }
    outcome
}

/// The script that runs `command` with its standard error in its standard output.
#[cfg(unix)]
fn merge_errors(command: &str) -> String {
    format!("exec 2>&1; {command}")
}

#[cfg(windows)]
fn merge_errors(command: &str) -> String {
    format!("({command}) 2>&1")
}

/// The shell that runs `script`: `sh -c`, or `cmd /C` on Windows, which every Windows has. The
/// script reaches `cmd` as it is, with no quoting added, so its own quotes keep their meaning.
#[cfg(unix)]
fn shell(script: &str) -> Command {
    let mut command = Command::new("sh");
    command.arg("-c").arg(script);
    command
}

#[cfg(windows)]
fn shell(script: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("cmd");
    command
        .args(["/D", "/S", "/C"])
        .raw_arg(format!("\"{script}\""));
    command
}

fn run_shell(dir: &Path, script: &str, timeout: Duration, keep: usize) -> SetupOutcome {
    let mut command = shell(script);
    command
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let spawned = process::spawn_group(&mut command);
    let mut child = match spawned {
        Ok(child) => child,
        Err(e) => {
            return SetupOutcome {
                exit: None,
                timed_out: false,
                output: format!("{NOT_STARTED}{e}"),
            };
        }
    };
    let mut stdout = child.stdout.take().expect("piped stdout");
    let reader = std::thread::spawn(move || {
        let mut tail: Vec<u8> = Vec::new();
        let mut chunk = [0_u8; 8192];
        while let Ok(n) = stdout.read(&mut chunk) {
            if n == 0 {
                break;
            }
            tail.extend_from_slice(&chunk[..n]);
            if tail.len() > keep * 2 {
                tail.drain(..tail.len() - keep);
            }
        }
        if tail.len() > keep {
            tail.drain(..tail.len() - keep);
        }
        String::from_utf8_lossy(&tail).into_owned()
    });
    let deadline = Instant::now() + timeout;
    let (exit, timed_out) = loop {
        match child.try_wait() {
            Ok(Some(status)) => break (status.code(), false),
            Ok(None) if Instant::now() >= deadline => {
                // The whole group, so a grandchild does not keep the pipe open.
                process::kill_group(child.id());
                let _ = child.wait();
                break (None, true);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => break (None, false),
        }
    };
    let mut output = reader.join().unwrap_or_default();
    if timed_out {
        output.push_str(&format!(
            "\nThe setup command was stopped after {} seconds.",
            timeout.as_secs()
        ));
    }
    SetupOutcome {
        exit,
        timed_out,
        output,
    }
}

/// A seed path that is safe to copy: relative, with no `..`, and not empty.
pub fn is_seed_path(path: &str) -> bool {
    let p = Path::new(path);
    !path.trim().is_empty()
        && !p.is_absolute()
        && p.components().all(|c| matches!(c, Component::Normal(_)))
}

/// Copies each ignored folder (such as `node_modules`) that the main checkout has and the
/// worktree lacks, by copy-on-write where the file system supports it (`cp -c` on macOS,
/// `cp --reflink=auto` elsewhere), so a second checkout of a large dependency folder costs
/// almost no disk. Returns one line per path that was copied or could not be, in `lang`.
pub fn seed(repo: &Path, worktree: &Path, paths: &[String], lang: Lang) -> Vec<String> {
    let mut notes = Vec::new();
    for path in paths.iter().filter(|p| is_seed_path(p)) {
        let (from, to) = (repo.join(path), worktree.join(path));
        if !from.exists() || to.exists() {
            continue;
        }
        if let Some(parent) = to.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let copied = copy_folder(&from, &to);
        notes.push(
            match &copied {
                Ok(()) => SeedNote::Seeded(path),
                Err(why) => SeedNote::Failed(path, why),
            }
            .line(lang),
        );
    }
    notes
}

/// Copies the folder `from` to `to`, by copy-on-write where the file system supports it. The
/// error is what the copier said.
#[cfg(unix)]
fn copy_folder(from: &Path, to: &Path) -> Result<(), String> {
    let flags = if cfg!(target_os = "macos") {
        "-cR"
    } else {
        "-R --reflink=auto"
    };
    let script = format!("cp {flags} \"$1\" \"$2\"");
    let outcome = run_shell_args(&script, &[from, to], SEED_TIMEOUT);
    match outcome.exit {
        Some(0) => Ok(()),
        _ => Err(outcome.output.trim().to_owned()),
    }
}

/// Windows has no `cp` to call, so the folder is copied file by file.
#[cfg(windows)]
fn copy_folder(from: &Path, to: &Path) -> Result<(), String> {
    fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            let target = to.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                copy_tree(&entry.path(), &target)?;
            } else {
                std::fs::copy(entry.path(), &target)?;
            }
        }
        Ok(())
    }
    copy_tree(from, to).map_err(|error| error.to_string())
}

pub(super) fn run_shell_args(script: &str, args: &[&Path], timeout: Duration) -> SetupOutcome {
    let quoted: Vec<String> = args
        .iter()
        .map(|a| format!("'{}'", a.to_string_lossy().replace('\'', "'\\''")))
        .collect();
    run_shell(
        Path::new("/"),
        &format!("exec 2>&1; set -- {}; {script}", quoted.join(" ")),
        timeout,
        2048,
    )
}
