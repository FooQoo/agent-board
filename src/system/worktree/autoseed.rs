//! Seeding a new worktree with the dependency and build folders the project's folder already
//! has, when the project did not name any (`seed_paths` unset).
//!
//! Only well-known folders that git ignores are considered, and they are copied only by a
//! copy-on-write clone, which costs almost no disk. A volume that cannot clone gets no seed: a
//! plain copy of a multi-gigabyte folder for every card is worse than a card that installs its
//! own dependencies. Nothing here fails a run; every problem becomes a line of the log.
//!
//! The project's `setup_command` stays empty by default, on purpose: the seed provides the
//! dependencies, and running a package manager on its own would execute project scripts and
//! reach the network without anyone having asked for it.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::seed_note::SeedNote;
use super::setup::{SEED_TIMEOUT, run_shell_args};
use crate::foundation::lang::Lang;

/// Folders, relative to the project's folder, that hold dependencies or build output.
pub const AUTO_SEED_CANDIDATES: &[&str] = &[
    "target",
    "node_modules",
    "web/node_modules",
    "e2e/node_modules",
    "docs/node_modules",
    ".venv",
    "venv",
    "vendor/bundle",
    ".gradle",
    "build",
    "dist",
];

/// A folder larger than this is not seeded.
pub const AUTO_SEED_MAX_BYTES: u64 = 20 * 1024 * 1024 * 1024;

/// How one copy-on-write attempt ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CowResult {
    Copied,
    /// The volume cannot clone files; nothing was left at the destination.
    Unsupported,
    Failed(String),
}

/// Copies the folder `from` to the new path `to` by cloning, never by a full copy.
pub type CowCopier = fn(&Path, &Path) -> CowResult;

/// The real copier: `cp -c -R` on macOS, `cp --reflink=always -R` elsewhere; on Windows it
/// reports that the volume cannot clone.
pub fn cow_copy(from: &Path, to: &Path) -> CowResult {
    // Windows has no `cp` to clone with, and a copy of the whole folder is never made here.
    if cfg!(windows) {
        return CowResult::Unsupported;
    }
    let script = if cfg!(target_os = "macos") {
        "cp -c -R \"$1\" \"$2\""
    } else {
        "cp --reflink=always -R \"$1\" \"$2\""
    };
    let outcome = run_shell_args(script, &[from, to], SEED_TIMEOUT);
    if outcome.exit == Some(0) {
        return CowResult::Copied;
    }
    let _ = std::fs::remove_dir_all(to);
    let text = outcome.output.to_lowercase();
    let unsupported = [
        "not supported",
        "cross-device",
        "invalid argument",
        "not permitted",
    ];
    if !outcome.timed_out && unsupported.iter().any(|w| text.contains(w)) {
        CowResult::Unsupported
    } else {
        CowResult::Failed(outcome.output.trim().to_owned())
    }
}

/// Whether git ignores `path` (relative to `repo`) and does not track it.
fn is_ignored(repo: &Path, path: &str) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["check-ignore", "-q", "--", path])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Whether the folder's files add up to more than `cap` bytes, stopping as soon as they do.
/// Symlinks are not followed.
fn size_over(dir: &Path, cap: u64) -> bool {
    let mut total = 0_u64;
    let mut stack: Vec<PathBuf> = vec![dir.to_owned()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                total += meta.len();
                if total > cap {
                    return true;
                }
            }
        }
    }
    false
}

/// Copies the candidate folders that exist, are ignored, and fit the size cap. Returns one line
/// for each folder copied or skipped for a reason worth knowing, in `lang`.
pub fn auto_seed(
    repo: &Path,
    worktree: &Path,
    copier: CowCopier,
    max_bytes: u64,
    lang: Lang,
) -> Vec<String> {
    let mut notes = Vec::new();
    for path in AUTO_SEED_CANDIDATES {
        let (from, to) = (repo.join(path), worktree.join(path));
        let Ok(meta) = std::fs::symlink_metadata(&from) else {
            continue;
        };
        // A symlink could point outside the project; only a real folder is copied.
        if !meta.is_dir() || to.exists() || !is_ignored(repo, path) {
            continue;
        }
        if size_over(&from, max_bytes) {
            notes.push(SeedNote::TooLarge(path, max_bytes).line(lang));
            continue;
        }
        if let Some(parent) = to.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match copier(&from, &to) {
            CowResult::Copied => notes.push(SeedNote::SeededByClone(path).line(lang)),
            CowResult::Unsupported => {
                notes.push(SeedNote::NoClone.line(lang));
                return notes;
            }
            CowResult::Failed(why) => notes.push(SeedNote::Failed(path, &why).line(lang)),
        }
    }
    notes
}
