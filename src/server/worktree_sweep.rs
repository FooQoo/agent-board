//! Keeps the cards' git worktrees in order while the server runs: once at start (repair, retry
//! interrupted creations, report stray folders), then every few minutes it decides from each
//! card whether its worktree stays. A finished card's worktree goes as soon as its branch is in
//! main, and an archived or deleted card's goes when it holds nothing; a worktree that holds
//! unsaved work is kept with the reason (see `runtime::worktree`). What a sweep removed, and
//! each new reason to keep one, goes to the server's log.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use super::AppState;
use crate::clock::{Clock, SystemClock};
use crate::domain::{Column, ProjectId};
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::runtime::worktree::{CardFate, Sweep};

const INTERVAL: Duration = Duration::from_secs(180);

/// The reason each worktree was last kept for, so the log says it once rather than every sweep.
type KeptReasons = HashMap<(String, i64), String>;

pub(super) fn spawn(state: &Arc<AppState>) {
    let state = state.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(INTERVAL);
        let mut first = true;
        let mut kept = KeptReasons::new();
        loop {
            tick.tick().await;
            let state = state.clone();
            let startup = std::mem::take(&mut first);
            let mut seen = std::mem::take(&mut kept);
            kept = tokio::task::spawn_blocking(move || {
                run_once(&state, startup, &mut seen);
                seen
            })
            .await
            .unwrap_or_default();
        }
    });
}

fn run_once(state: &AppState, startup: bool, kept: &mut KeptReasons) {
    let manager = &state.runtime.worktrees;
    if startup {
        match manager.reconcile() {
            Ok(report) => {
                for orphan in &report.orphans {
                    eprintln!(
                        "A folder under the worktrees root belongs to no card and was left alone: {}",
                        orphan.display()
                    );
                }
            }
            Err(e) => eprintln!("The worktrees were not reconciled: {e}"),
        }
    }
    let files = FileStore::open(&state.shared);
    let now = SystemClock.now().timestamp();
    match manager.sweep(now, |project, task| fate(state, &files, project, task)) {
        Ok(sweep) => {
            for row in &sweep.removed {
                let _ = files.unbind_worktree(&row.path);
            }
            for line in log_lines(&sweep, kept) {
                eprintln!("{line}");
            }
        }
        Err(e) => eprintln!("The worktrees were not swept: {e}"),
    }
}

/// What a sweep did, for the log: how many worktrees it removed, and each worktree it kept for
/// a reason that is new since the last sweep. Nothing when nothing changed.
fn log_lines(sweep: &Sweep, kept: &mut KeptReasons) -> Vec<String> {
    let mut lines = Vec::new();
    if !sweep.removed.is_empty() {
        let cards: Vec<String> = sweep
            .removed
            .iter()
            .map(|w| {
                if w.task_id < 0 {
                    "an epic's run".to_owned()
                } else {
                    format!("#{}", w.task_id)
                }
            })
            .collect();
        lines.push(format!(
            "The worktree sweep removed {} worktree(s), of card(s) {}.",
            sweep.removed.len(),
            cards.join(", ")
        ));
    }
    let mut now_kept = KeptReasons::new();
    for (project, task, why) in &sweep.kept {
        let key = (project.clone(), *task);
        if kept.get(&key) != Some(why) {
            let what = if *task < 0 {
                "an epic's run".to_owned()
            } else {
                format!("card #{task}")
            };
            lines.push(format!(
                "The worktree sweep kept the worktree of {what} (project {project}): {why}."
            ));
        }
        now_kept.insert(key, why.clone());
    }
    *kept = now_kept;
    lines
}

/// What the board says about a card: archived, finished, deleted, or still going. The worktree of
/// an epic's run (a negative key) follows the epic: it stays until every card of the epic is done
/// or archived, whichever card that is.
pub(super) fn fate(state: &AppState, files: &FileStore, project: &str, task: i64) -> CardFate {
    let Ok(id) = project.parse::<ProjectId>() else {
        return CardFate::Active;
    };
    if crate::runtime::is_run_key(task) {
        let epic = match state.runtime.store.epic_of_run_key(project, task) {
            Ok(Some(epic)) => epic,
            // A released key belongs to a deleted epic.
            Ok(None) => return CardFate::Gone,
            Err(_) => return CardFate::Active,
        };
        let Ok(view) = crate::runtime::run_state::view::board(&files, &id) else {
            return CardFate::Active;
        };
        return match super::epic_run::epic_fate(&state.shared, &id, &view, &epic) {
            super::epic_run::EpicFate::Active => CardFate::Active,
            super::epic_run::EpicFate::Done => CardFate::Done,
            super::epic_run::EpicFate::Gone => CardFate::Gone,
        };
    }
    match crate::runtime::run_state::view::task(&files, &id, task) {
        Ok(view) if view.archived_at.is_some() => CardFate::Archived,
        Ok(view) if view.task_status == Column::Done => CardFate::Done,
        Ok(_) => CardFate::Active,
        Err(CliError::TaskNotFound { .. } | CliError::ProjectNotFound { .. }) => CardFate::Gone,
        Err(_) => CardFate::Active,
    }
}

#[cfg(test)]
mod tests {
    use super::{KeptReasons, log_lines};
    use crate::runtime::worktree::Sweep;

    #[test]
    fn the_log_says_each_reason_to_keep_a_worktree_once() {
        let mut seen = KeptReasons::new();
        let sweep = Sweep {
            kept: vec![("p1".into(), 7, "it has uncommitted changes".into())],
            ..Sweep::default()
        };
        let first = log_lines(&sweep, &mut seen);
        assert_eq!(first.len(), 1);
        assert!(first[0].contains("card #7") && first[0].contains("uncommitted"));
        assert!(log_lines(&sweep, &mut seen).is_empty());
        assert!(log_lines(&Sweep::default(), &mut seen).is_empty());
        // Kept again after it was not, it is said again.
        assert_eq!(log_lines(&sweep, &mut seen).len(), 1);
    }
}
