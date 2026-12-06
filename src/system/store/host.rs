use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;

use crate::system::execution::LiveHub;
use crate::system::scheduler::SchedulerStore;
use crate::system::worktree::WorktreeManager;
use crate::system::{store::RuntimeError, store::RuntimeStore, store::WorkId};

/// Shared runtime surface for CLI and HTTP handlers: commits to SQLite first,
/// then wakes the Agent Board worker.
pub struct RuntimeHost {
    pub store: RuntimeStore,
    pub scheduler: SchedulerStore,
    /// The Claude Code sessions that take messages while they run.
    pub live: LiveHub,
    /// The git worktrees cards run in, under the data area beside the database.
    pub worktrees: WorktreeManager,
    wake: Arc<Notify>,
    swept: Notify,
    manual_runs: Mutex<VecDeque<WorkId>>,
}

impl RuntimeHost {
    pub fn open(database: &Path, shared: &Path) -> Result<Arc<Self>, RuntimeError> {
        let store = RuntimeStore::open(database)?;
        let scheduler = SchedulerStore::with_board(store.clone(), shared);
        let data_dir = database
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let worktrees = WorktreeManager::new(store.clone(), data_dir)
            .map_err(|e| RuntimeError::Io(std::io::Error::other(e.to_string())))?;
        Ok(Arc::new(Self {
            store,
            scheduler,
            live: LiveHub::default(),
            worktrees,
            wake: Arc::new(Notify::new()),
            swept: Notify::new(),
            manual_runs: Mutex::new(VecDeque::new()),
        }))
    }

    /// Wakes the worker after a change it should act on.
    pub fn wake_worker(&self) {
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
