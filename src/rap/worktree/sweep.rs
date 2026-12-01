//! The periodic sweep: deciding, from each card, whether its worktree stays. A finished card's
//! worktree goes as soon as its branch is in main, an archived card's goes in any case, and one
//! that holds unsaved work of a card that is only done is kept with the reason.

use std::collections::BTreeSet;
use std::path::PathBuf;

use super::git::Git;
use super::{Mode, State, Worktree, WorktreeError, WorktreeManager};

/// How long a finished card's clean worktree whose branch is not in main yet stays before it is
/// removed.
pub const RETENTION_SECONDS: i64 = 7 * 24 * 60 * 60;

/// What the board knows about the card a worktree belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardFate {
    Active,
    Done,
    /// The card was archived: a person decided its work is no longer needed.
    Archived,
    /// The card was deleted.
    Gone,
}

/// What a sweep did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Sweep {
    /// Worktrees that were removed.
    pub removed: Vec<Worktree>,
    pub retained: usize,
    /// Worktrees kept because removing them would lose work, with why.
    pub kept: Vec<(String, i64, String)>,
}

impl WorktreeManager {
    /// Looks at every worktree that no run holds and decides, from its card, whether it stays.
    ///
    /// - A finished card's worktree that holds nothing unsaved (no uncommitted change, no commit
    ///   that is neither on the base nor on a remote) is removed at once when its branch is in
    ///   the base, and otherwise retained for a week and then removed. A worktree that does hold
    ///   something is retained with the reason, with no end date, and is never removed by the
    ///   sweep.
    /// - The worktree of an archived card is removed even with uncommitted changes; its branch
    ///   stays when it has unpublished commits (see `discard`).
    /// - The worktree of a deleted card is removed at once when it holds nothing, else kept.
    /// - A worktree that a run uses, or that someone other than the board locked, is never
    ///   removed.
    /// - A card that is active again takes its retained worktree back.
    pub fn sweep(
        &self,
        now: i64,
        fate: impl Fn(&str, i64) -> CardFate,
    ) -> Result<Sweep, WorktreeError> {
        let mut report = Sweep::default();
        let mut fetched = BTreeSet::new();
        for listed in self.store.worktrees()? {
            // One card at a time, so a start of the card cannot meet its removal half way.
            let _gate = self.gate.lock().unwrap_or_else(|e| e.into_inner());
            let Some(row) = self.store.worktree_of(&listed.project_id, listed.task_id)? else {
                continue;
            };
            if row.mode == Mode::Worktree && row.state == State::Removing {
                match self.resume_removal(&row.project_id, row.task_id) {
                    Ok(Some(_)) => report.removed.push(row),
                    Ok(None) => {}
                    Err(e) => report
                        .kept
                        .push((row.project_id, row.task_id, e.to_string())),
                }
                continue;
            }
            if row.mode != Mode::Worktree || !matches!(row.state, State::Ready | State::Retained) {
                continue;
            }
            let (project, task) = (row.project_id.as_str(), row.task_id);
            match fate(project, task) {
                CardFate::Active => {
                    if row.state == State::Retained {
                        self.store
                            .set_worktree_note(project, task, State::Ready, "", None)?;
                    }
                }
                CardFate::Done => self.sweep_done(row, now, &mut fetched, &mut report)?,
                CardFate::Archived => match self.discard(project, task) {
                    Ok(()) => report.removed.push(row),
                    Err(e) => {
                        self.keep(row, &format!("its card was archived, but {e}"), &mut report)?
                    }
                },
                CardFate::Gone => match self.remove(project, task) {
                    Ok(()) => report.removed.push(row),
                    Err(e) => {
                        self.keep(row, &format!("its card was deleted, but {e}"), &mut report)?
                    }
                },
            }
        }
        Ok(report)
    }

    /// A finished card's clean worktree goes at once when its branch is in the base it was cut
    /// from (main). One that is clean but not merged yet, or whose merge cannot be checked, is
    /// retained for a week; one that holds unsaved work is kept with the reason.
    fn sweep_done(
        &self,
        row: Worktree,
        now: i64,
        fetched: &mut BTreeSet<PathBuf>,
        report: &mut Sweep,
    ) -> Result<(), WorktreeError> {
        let (project, task) = (row.project_id.as_str(), row.task_id);
        // Uncommitted changes keep it whatever the branch is; checked first, so such a worktree
        // costs no fetch.
        let dirty = row.path.is_dir()
            && match Git::new(&row.repo_root).status(&row.path) {
                Ok(status) => !status.is_empty(),
                Err(e) => {
                    report.kept.push((row.project_id, task, e.to_string()));
                    return Ok(());
                }
            };
        if dirty {
            return self.keep(row, "it has uncommitted changes", report);
        }
        // Fetching the base first lets a branch merged on the remote count as saved.
        let merged = self.merged(&row, fetched).unwrap_or(false);
        if !merged {
            match self.inspect_row(&row).map(|i| i.reason()) {
                Ok(Some(why)) => return self.keep(row, &why, report),
                Err(e) => {
                    report.kept.push((row.project_id, task, e.to_string()));
                    return Ok(());
                }
                Ok(None) => {}
            }
        }
        let expired = row.retained_until.is_some_and(|until| until <= now);
        if merged || expired {
            match self.remove(project, task) {
                Ok(()) => report.removed.push(row),
                Err(e) => report.kept.push((row.project_id, task, e.to_string())),
            }
        } else if row.retained_until.is_none() {
            let note = format!(
                "The card is done, but its branch is not in {} yet; the worktree is removed \
                 after 7 days.",
                row.base_ref
            );
            self.store.set_worktree_note(
                project,
                task,
                State::Retained,
                &note,
                Some(now + RETENTION_SECONDS),
            )?;
            report.retained += 1;
        }
        Ok(())
    }

    /// Whether every commit of the worktree's branch is in its base. The base is fetched at
    /// most once per repository and sweep, and only when the local refs do not show it yet.
    fn merged(
        &self,
        row: &Worktree,
        fetched: &mut BTreeSet<PathBuf>,
    ) -> Result<bool, WorktreeError> {
        let git = Git::new(&row.repo_root);
        if !git.branch_exists(&row.branch) {
            return Ok(false);
        }
        if git.merged_into_base(&row.branch, &row.base_ref)? {
            return Ok(true);
        }
        if !fetched.insert(row.repo_root.clone()) {
            return Ok(false);
        }
        git.fetch_base(&row.base_ref);
        Ok(git.merged_into_base(&row.branch, &row.base_ref)?)
    }

    /// Keeps a worktree with the reason, with no end date: the sweep never removes it.
    fn keep(&self, row: Worktree, why: &str, report: &mut Sweep) -> Result<(), WorktreeError> {
        let why = why.trim().trim_end_matches('.');
        self.store.set_worktree_note(
            &row.project_id,
            row.task_id,
            State::Retained,
            &format!("Kept: {why}."),
            None,
        )?;
        report
            .kept
            .push((row.project_id, row.task_id, why.to_owned()));
        Ok(())
    }
}
