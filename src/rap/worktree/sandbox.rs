//! What a Codex `workspace-write` sandbox must also be allowed to write for `git commit` to work
//! inside a linked worktree.
//!
//! A linked worktree keeps its index, `HEAD`, and locks in `<common>/worktrees/<name>`, while
//! objects, refs, and reflogs live in the main repository's git directory. The sandbox makes any
//! `.git` below a writable root read-only, so the whole git directory cannot be added as a root
//! (it stays read-only); its subfolders can. Claude Code has no such sandbox and needs nothing.

use std::path::{Path, PathBuf};

/// The git folders to add as extra writable roots for a run in `workspace`: empty for a normal
/// checkout, whose `.git` is inside the workspace, and for anything that is not a linked worktree.
pub fn git_writable_roots(workspace: &Path) -> Vec<PathBuf> {
    let Ok(pointer) = std::fs::read_to_string(workspace.join(".git")) else {
        return Vec::new();
    };
    let Some(gitdir) = pointer.trim().strip_prefix("gitdir:").map(str::trim) else {
        return Vec::new();
    };
    let gitdir = workspace.join(gitdir);
    let common = std::fs::read_to_string(gitdir.join("commondir"))
        .map(|rel| gitdir.join(rel.trim()))
        .unwrap_or_else(|_| gitdir.join("../.."));
    let (Ok(gitdir), Ok(common)) = (gitdir.canonicalize(), common.canonicalize()) else {
        return Vec::new();
    };
    vec![
        gitdir,
        common.join("objects"),
        common.join("refs"),
        common.join("logs"),
    ]
}

/// The `-c` value that adds them to the sandbox, as a TOML array of strings.
pub fn writable_roots_override(roots: &[PathBuf]) -> String {
    format!(
        "sandbox_workspace_write.writable_roots={}",
        roots_json(roots)
    )
}

/// The same list as a JSON array, which is also valid TOML for plain paths.
pub fn roots_json(roots: &[PathBuf]) -> String {
    let texts: Vec<String> = roots
        .iter()
        .map(|root| root.to_string_lossy().into_owned())
        .collect();
    serde_json::to_string(&texts).unwrap_or_else(|_| "[]".to_owned())
}
