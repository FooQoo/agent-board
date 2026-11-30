//! Keeps the cards' git worktrees in order while the server runs: once at start (repair, retry
//! interrupted creations, report stray folders), then every ten minutes it decides from each
//! card whether its worktree stays. Removal is the manager's safe removal, so a worktree that
//! holds unsaved work is kept (see `rap::worktree`).

use std::sync::Arc;
use std::time::Duration;

use super::AppState;
use crate::clock::{Clock, SystemClock};
use crate::domain::{Column, ProjectId};
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::rap::worktree::CardFate;

const INTERVAL: Duration = Duration::from_secs(600);

pub(super) fn spawn(state: &Arc<AppState>) {
    let state = state.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(INTERVAL);
        let mut first = true;
        loop {
            tick.tick().await;
            let state = state.clone();
            let startup = std::mem::take(&mut first);
            let _ = tokio::task::spawn_blocking(move || run_once(&state, startup)).await;
        }
    });
}

fn run_once(state: &AppState, startup: bool) {
    let manager = &state.rap.worktrees;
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
    match manager.sweep(now, |project, task| fate(&files, project, task)) {
        Ok(sweep) => {
            for row in &sweep.removed {
                let _ = files.unbind_worktree(&row.path);
            }
        }
        Err(e) => eprintln!("The worktrees were not swept: {e}"),
    }
}

/// What the board says about a card: finished, deleted, or still going.
pub(super) fn fate(files: &FileStore, project: &str, task: i64) -> CardFate {
    let Ok(id) = project.parse::<ProjectId>() else {
        return CardFate::Active;
    };
    match files.task(&id, task) {
        Ok(view) if view.task_status == Column::Done => CardFate::Done,
        Ok(_) => CardFate::Active,
        Err(CliError::TaskNotFound { .. } | CliError::ProjectNotFound { .. }) => CardFate::Gone,
        Err(_) => CardFate::Active,
    }
}
