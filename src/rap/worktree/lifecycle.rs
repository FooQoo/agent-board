//! What happens to a worktree after its card ran: looking at what a removal would lose,
//! putting the worktrees back in order after a restart, and keeping a finished card's worktree
//! for a week before it goes. Nothing here deletes work: a worktree with uncommitted changes
//! or unpublished commits is kept and the reason is recorded, and a folder no row names is
//! only reported.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::Serialize;

use super::git::Git;
use super::{Mode, State, Worktree, WorktreeError, WorktreeManager};
use crate::rap::RapError;

/// How long a finished card's clean worktree stays before it is removed.
pub const RETENTION_SECONDS: i64 = 7 * 24 * 60 * 60;

/// What the board knows about the card a worktree belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardFate {
    Active,
    Done,
    /// The card was deleted.
    Gone,
}

/// What removing a worktree would lose, for a confirmation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    /// Lines of `git status --porcelain`: uncommitted changes and untracked files.
    pub changes: Vec<String>,
    /// The first commits of the branch that are on neither the base nor a remote.
    pub unpublished_commits: Vec<String>,
}

impl Inspection {
    pub fn is_clean(&self) -> bool {
        self.changes.is_empty() && self.unpublished_commits.is_empty()
    }

    /// The reason a safe removal is refused, if it is.
    pub fn reason(&self) -> Option<String> {
        if !self.changes.is_empty() {
            Some("it has uncommitted changes".to_owned())
        } else if !self.unpublished_commits.is_empty() {
            Some(format!(
                "its branch has {} commit(s) that are not on the base or a remote",
                self.unpublished_commits.len()
            ))
        } else {
            None
        }
    }
}

/// What a start-up reconcile found and did.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reconcile {
    pub repositories_repaired: usize,
    /// Worktrees whose creation was interrupted and was finished or failed again.
    pub retried: Vec<(String, i64)>,
    /// Worktrees whose folder is gone; they are made again when their card runs.
    pub missing: Vec<(String, i64)>,
    /// Worktrees whose removal had stopped half way and was finished.
    pub removals_finished: Vec<(String, i64)>,
    /// Worktrees marked in use that no run holds any more.
    pub released: usize,
    /// Folders under the worktrees root that no row names; never deleted.
    pub orphans: Vec<PathBuf>,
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
    /// What removing a card's worktree would lose.
    pub fn inspect(&self, project_id: &str, task_id: i64) -> Result<Inspection, WorktreeError> {
        let row = self.row(project_id, task_id)?;
        self.inspect_row(&row)
    }

    fn row(&self, project_id: &str, task_id: i64) -> Result<Worktree, WorktreeError> {
        self.store
            .worktree_of(project_id, task_id)?
            .ok_or_else(|| RapError::NotFound("worktree").into())
    }

    fn inspect_row(&self, row: &Worktree) -> Result<Inspection, WorktreeError> {
        let git = Git::new(&row.repo_root);
        let changes = if row.path.is_dir() && row.mode == Mode::Worktree {
            git.status(&row.path)?.lines().map(str::to_owned).collect()
        } else {
            Vec::new()
        };
        let unpublished_commits = if row.mode == Mode::Worktree && git.branch_exists(&row.branch) {
            git.unpublished_subjects(&row.branch, &row.base_sha)?
        } else {
            Vec::new()
        };
        Ok(Inspection {
            changes,
            unpublished_commits,
        })
    }

    /// Removes a worktree whose uncommitted changes a person has agreed to lose. The branch is
    /// kept when it has commits that are not published, so those are never lost.
    pub fn discard(&self, project_id: &str, task_id: i64) -> Result<(), WorktreeError> {
        let row = self.row(project_id, task_id)?;
        if row.state == State::InUse {
            return Err(WorktreeError::Refused("a run is using it".to_owned()));
        }
        let inspection = self.inspect_row(&row)?;
        let _removal = self.removal.lock().unwrap_or_else(|e| e.into_inner());
        let git = Git::new(&row.repo_root);
        self.store
            .set_worktree_state(project_id, task_id, State::Removing, None)?;
        if row.path.is_dir() {
            let _ = git.unlock(&row.path);
            git.remove_worktree_discarding(&row.path)?;
        }
        git.prune()?;
        if inspection.unpublished_commits.is_empty() && git.branch_exists(&row.branch) {
            git.delete_branch(&row.branch)?;
        }
        self.store
            .set_worktree_state(project_id, task_id, State::Removed, None)?;
        Ok(())
    }

    /// Puts the worktrees back in order after a restart: repairs and prunes each repository,
    /// finishes interrupted creations, notes folders that are gone, releases worktrees that no
    /// run holds, and reports folders no row names.
    pub fn reconcile(&self) -> Result<Reconcile, WorktreeError> {
        let rows: Vec<Worktree> = self
            .store
            .worktrees()?
            .into_iter()
            .filter(|w| w.mode == Mode::Worktree && w.state != State::Removed)
            .collect();
        let mut report = Reconcile::default();
        let repos: BTreeSet<&PathBuf> = rows.iter().map(|w| &w.repo_root).collect();
        for repo in repos.into_iter().filter(|r| r.is_dir()) {
            let git = Git::new(repo);
            let _ = git.repair();
            let _ = git.prune();
            report.repositories_repaired += 1;
        }
        for row in &rows {
            let key = (row.project_id.clone(), row.task_id);
            match row.state {
                State::Creating | State::Failed if row.repo_root.is_dir() => {
                    let _gate = self.gate.lock().unwrap_or_else(|e| e.into_inner());
                    let done = self.create(row).is_ok() && self.prepare(row).is_ok();
                    let state = if done { State::Ready } else { State::Failed };
                    self.store.set_worktree_state(&key.0, key.1, state, None)?;
                    report.retried.push(key);
                }
                State::Removing => {
                    if let Ok(Some(_)) = self.resume_removal(&key.0, key.1) {
                        report.removals_finished.push(key);
                    }
                }
                State::Ready | State::Retained | State::InUse if !row.path.is_dir() => {
                    self.store.set_worktree_note(
                        &key.0,
                        key.1,
                        State::Failed,
                        "The folder is missing; it is made again when the card runs.",
                        None,
                    )?;
                    report.missing.push(key);
                }
                State::InUse => {
                    let run = self.store.board_run_state(&key.0, key.1)?;
                    if !matches!(run.state, "queued" | "running") {
                        self.store
                            .set_worktree_state(&key.0, key.1, State::Ready, None)?;
                        report.released += 1;
                    }
                }
                _ => {}
            }
        }
        report.orphans = self.orphans()?;
        Ok(report)
    }

    /// Looks at every worktree that no run holds and decides, from its card, whether it stays.
    ///
    /// - A finished card's worktree is retained for a week and then removed, only while it holds
    ///   nothing that is not saved: no uncommitted change, no commit that is neither on the base
    ///   nor on a remote. A worktree that does hold something is retained with the reason, with
    ///   no end date, and is never removed by the sweep.
    /// - The worktree of a deleted card is removed at once when it holds nothing, else kept.
    /// - A card that is active again takes its retained worktree back.
    pub fn sweep(
        &self,
        now: i64,
        fate: impl Fn(&str, i64) -> CardFate,
    ) -> Result<Sweep, WorktreeError> {
        let mut report = Sweep::default();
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
                CardFate::Done => {
                    let blocker = self.inspect_row(&row).map(|i| i.reason());
                    match blocker {
                        Ok(None) if row.state == State::Ready => {
                            let until = now + RETENTION_SECONDS;
                            let note = "The card is done; the worktree is removed after 7 days.";
                            self.store.set_worktree_note(
                                project,
                                task,
                                State::Retained,
                                note,
                                Some(until),
                            )?;
                            report.retained += 1;
                        }
                        Ok(None) if row.retained_until.is_some_and(|until| until <= now) => {
                            match self.remove(project, task) {
                                Ok(()) => report.removed.push(row),
                                Err(e) => report.kept.push((row.project_id, task, e.to_string())),
                            }
                        }
                        Ok(None) => {}
                        Ok(Some(why)) => {
                            let note = format!("Kept: {why}.");
                            self.store.set_worktree_note(
                                project,
                                task,
                                State::Retained,
                                &note,
                                None,
                            )?;
                            report.kept.push((row.project_id, task, why));
                        }
                        Err(e) => report.kept.push((row.project_id, task, e.to_string())),
                    }
                }
                CardFate::Gone => match self.remove(project, task) {
                    Ok(()) => report.removed.push(row),
                    Err(e) => {
                        let note = format!("Kept: its card was deleted, but {e}");
                        self.store.set_worktree_note(
                            project,
                            task,
                            State::Retained,
                            &note,
                            None,
                        )?;
                        report.kept.push((row.project_id, task, e.to_string()));
                    }
                },
            }
        }
        Ok(report)
    }
}
