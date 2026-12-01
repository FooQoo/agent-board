//! Finishing a removal, and saying why no worktree can be made.
//!
//! A removal is checked before it starts: the worktree has no uncommitted change and its branch
//! no unpublished commit, or a person agreed to lose the changes. `git worktree remove` can
//! still stop half way (a file it could not delete, a crash), and leave a folder whose files
//! are partly gone. Git then sees every missing file as a deletion and refuses to remove the
//! rest, so the row would stay `removing` for ever. Here such a removal is finished:
//!
//! - A folder whose only changes are deleted files is removed with force: every file that is
//!   left is in its branch's last commit.
//! - A folder whose link to the repository (`.git`) git had already deleted is deleted: it was
//!   checked when the removal began, and git can no longer look at it.
//! - A folder with any other change is kept, with the reason, and is never removed by itself.
//! - A branch that has unpublished commits is kept.

use super::git::Git;
use super::{State, Worktree, WorktreeError, WorktreeManager};

impl WorktreeManager {
    /// Finishes the removal of a card's worktree that stopped half way, at start or in the
    /// periodic sweep. Returns the row when it was removed now; `None` when it is not being
    /// removed (another removal finished it first, or it never was).
    pub(super) fn resume_removal(
        &self,
        project_id: &str,
        task_id: i64,
    ) -> Result<Option<Worktree>, WorktreeError> {
        let _removal = self.removal.lock().unwrap_or_else(|e| e.into_inner());
        match self.store.worktree_of(project_id, task_id)? {
            Some(row) if row.state == State::Removing => {
                self.finish_removal(&row)?;
                Ok(Some(row))
            }
            _ => Ok(None),
        }
    }

    /// Removes the folder, its registration, and its branch (unless the branch holds unpublished
    /// commits) of a worktree whose removal was checked and begun, then marks it removed. The
    /// caller holds `removal`.
    pub(super) fn finish_removal(&self, row: &Worktree) -> Result<(), WorktreeError> {
        let git = Git::new(&row.repo_root);
        // A locked registration is never pruned, so unlock it even when the folder is gone.
        let _ = git.unlock(&row.path);
        if row.path.is_dir() && git.remove_worktree(&row.path).is_err() {
            self.clear_partial(row, &git)?;
        }
        git.prune()?;
        if git.branch_exists(&row.branch)
            && (git.unpublished_commits(&row.branch, &row.base_sha)? == 0
                || git
                    .merged_into_base(&row.branch, &row.base_ref)
                    .unwrap_or(false))
        {
            git.delete_branch(&row.branch)?;
        }
        self.store
            .set_worktree_state(&row.project_id, row.task_id, State::Removed, None)?;
        Ok(())
    }

    /// Removes a folder that a plain `git worktree remove` refused, when nothing in it is lost.
    fn clear_partial(&self, row: &Worktree, git: &Git) -> Result<(), WorktreeError> {
        // Without its `.git`, git would look at whatever repository holds the folder.
        if !row.path.join(".git").exists() {
            std::fs::remove_dir_all(&row.path)?;
            return Ok(());
        }
        let status = git.status(&row.path)?;
        if only_deletions(&status) {
            git.remove_worktree_discarding(&row.path)?;
            return Ok(());
        }
        let why = "it has uncommitted changes";
        self.store.set_worktree_note(
            &row.project_id,
            row.task_id,
            State::Retained,
            &format!("Kept: its removal stopped half way, and {why}."),
            None,
        )?;
        Err(WorktreeError::Refused(why.to_owned()))
    }

    /// Why no worktree can be made for a card: how many count against the limit, and for each,
    /// its card and why it stays.
    pub(super) fn limit_reason(
        &self,
        project_id: &str,
        task_id: i64,
        limit: i64,
    ) -> Result<String, WorktreeError> {
        let held: Vec<String> = self
            .store
            .worktrees()?
            .into_iter()
            .filter(|w| {
                counts_against_limit(w) && !(w.project_id == project_id && w.task_id == task_id)
            })
            .map(|w| {
                let what = if w.task_id < 0 {
                    "an epic's run".to_owned()
                } else {
                    format!("card #{}", w.task_id)
                };
                let card = if w.project_id == project_id {
                    what
                } else {
                    format!("{what} of another project")
                };
                format!("{card} ({})", why_it_stays(&w))
            })
            .collect();
        Ok(format!(
            "Waiting for a worktree: {} of {limit} worktrees exist, and none can be removed \
             without losing work: {}. Finish or remove one, or raise the limit.",
            held.len(),
            held.join("; ")
        ))
    }
}

/// Whether a row takes one of the places the worktree limit allows. A removal that is under
/// way or done takes none.
pub(super) fn counts_against_limit(row: &Worktree) -> bool {
    row.mode == super::Mode::Worktree && !matches!(row.state, State::Removing | State::Removed)
}

fn why_it_stays(row: &Worktree) -> String {
    let note = row.reason.trim().trim_end_matches('.');
    match row.state {
        State::Creating => "being made".to_owned(),
        State::InUse => "a run is using it".to_owned(),
        State::Ready => "its card is not done".to_owned(),
        State::Retained if !note.is_empty() => lower_first(note),
        State::Retained => "kept after its card was done".to_owned(),
        State::Failed if !note.is_empty() => format!("failed: {note}"),
        State::Failed => "its creation failed".to_owned(),
        State::Removing | State::Removed => "being removed".to_owned(),
    }
}

fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

/// Whether every line of `git status --porcelain` is a tracked file that was deleted, which is
/// what a folder that was partly deleted shows. An empty status is clean.
pub(super) fn only_deletions(status: &str) -> bool {
    status.lines().filter(|l| !l.is_empty()).all(|line| {
        let code = line.get(..2).unwrap_or("");
        code.contains('D') && code.chars().all(|c| c == 'D' || c == ' ')
    })
}

#[cfg(test)]
mod tests {
    use super::only_deletions;

    #[test]
    fn only_a_status_of_deleted_files_counts_as_a_partial_removal() {
        assert!(only_deletions(""));
        assert!(only_deletions(" D a.txt\nD  b/c.txt\n"));
        assert!(!only_deletions(" D a.txt\n M b.txt"));
        assert!(!only_deletions("?? new.txt"));
        assert!(!only_deletions("A  added.txt"));
    }
}
