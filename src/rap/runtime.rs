use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tokio::sync::{Notify, broadcast};

use super::scheduler::{LiveHub, SchedulerStore};
use super::worktree::WorktreeManager;
use super::{RapError, RapStore, WorkId};

#[derive(Debug, Clone, Serialize)]
pub struct RapEvent {
    pub kind: &'static str,
    pub work_id: Option<WorkId>,
    pub version: Option<i64>,
}

/// Shared runtime surface for CLI and HTTP handlers: commits to SQLite first,
/// then broadcasts a post-commit event to SSE subscribers and wakes the RAP worker.
pub struct RapRuntime {
    pub store: RapStore,
    pub scheduler: SchedulerStore,
    /// The Claude Code sessions that take messages while they run.
    pub live: LiveHub,
    /// The git worktrees cards run in, under the data area beside the database.
    pub worktrees: WorktreeManager,
    events: broadcast::Sender<RapEvent>,
    wake: Arc<Notify>,
    swept: Notify,
    manual_runs: Mutex<VecDeque<WorkId>>,
}

impl RapRuntime {
    pub fn open(database: &Path, shared: &Path) -> Result<Arc<Self>, RapError> {
        let store = RapStore::open(database)?;
        let scheduler = SchedulerStore::with_board(store.clone(), shared);
        let data_dir = database
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let worktrees = WorktreeManager::new(store.clone(), data_dir)
            .map_err(|e| RapError::Io(std::io::Error::other(e.to_string())))?;
        let (events, _) = broadcast::channel(128);
        Ok(Arc::new(Self {
            store,
            scheduler,
            live: LiveHub::default(),
            worktrees,
            events,
            wake: Arc::new(Notify::new()),
            swept: Notify::new(),
            manual_runs: Mutex::new(VecDeque::new()),
        }))
    }

    pub fn subscribe(&self) -> broadcast::Receiver<RapEvent> {
        self.events.subscribe()
    }

    pub fn notify(&self, kind: &'static str, work_id: Option<WorkId>, version: Option<i64>) {
        let _ = self.events.send(RapEvent {
            kind,
            work_id,
            version,
        });
        self.wake.notify_one();
    }

    pub fn enqueue_manual_run(&self, work_id: WorkId) {
        self.manual_runs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(work_id);
        self.wake.notify_one();
    }

    pub fn take_manual_run(&self) -> Option<WorkId> {
        self.manual_runs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pop_front()
    }

    /// Tell the run-state sweep that a round of the scheduler's worker is over.
    pub fn announce_sweep(&self) {
        self.swept.notify_one();
    }

    /// Completes after the worker's next round ends.
    pub async fn swept(&self) {
        self.swept.notified().await;
    }

    pub async fn woken(&self) {
        self.wake.notified().await;
    }
}
