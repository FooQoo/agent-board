//! Prepare the untracked scratch folder before a card starts using its worktree.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

use super::{Git, WorktreeError};

const DIRECTORY: &str = concat!(".", env!("BRAND_ID"), "-scratch");
const EXCLUDE: &str = concat!("/.", env!("BRAND_ID"), "-scratch/");

pub(super) fn prepare(worktree: &Path) -> Result<(), WorktreeError> {
    let exclude = Git::new(worktree).run(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        "info/exclude",
    ])?;
    add_exclude(Path::new(&exclude))?;

    let scratch = worktree.join(DIRECTORY);
    fs::create_dir_all(&scratch)?;
    if !fs::symlink_metadata(&scratch)?.is_dir() {
        return Err(
            io::Error::other(format!("the worktree's {DIRECTORY} must be a directory")).into(),
        );
    }
    Ok(())
}

fn add_exclude(exclude: &Path) -> io::Result<()> {
    if let Some(info) = exclude.parent() {
        fs::create_dir_all(info)?;
    }
    let mut file = OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .open(exclude)?;
    // Linked worktrees share this file, including worktrees from other Agent Board projects.
    file.lock()?;
    let mut contents = Vec::new();
    file.read_to_end(&mut contents)?;
    if !contents
        .split(|byte| *byte == b'\n')
        .any(|line| line.strip_suffix(b"\r").unwrap_or(line) == EXCLUDE.as_bytes())
    {
        let separator = if contents.is_empty() || contents.ends_with(b"\n") {
            ""
        } else {
            "\n"
        };
        file.write_all(format!("{separator}{EXCLUDE}\n").as_bytes())?;
    }
    Ok(())
}
