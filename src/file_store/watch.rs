//! Watching the shared folder for changes (ARCHITECTURE.md, "更新通知").
//!
//! `notify` reports paths on its own thread; the path is turned into a target
//! (one project, or the whole catalog) and queued. A tokio task keeps a
//! deadline per target, moved 200 ms forward by every new event, and reloads
//! the target when the deadline passes. The index compares the projection before and after the
//! reload, and the change sets it found go to the sink, so a save that changes no parsed data
//! is silent.
//!
//! Temporary files and `.internal/` are not canonical data, and neither is the
//! project README; their events are dropped before they reach the queue. The
//! project's `docs/` folder is the user's own files, not board data: its events
//! wait out the same 200 ms and then go to the docs sink, without a reload.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use notify::{PollWatcher, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::mpsc;
use tokio::time::Instant;

use super::FileStore;
use super::index::ProjectIndex;
use super::projection::ChangeSink;
use crate::domain::ProjectId;
use crate::error::{CliError, FileAction};
pub use classify::classify;
pub use mode::{POLL_INTERVAL, WatchMode};

/// How long a target waits for further events before it is reloaded.
pub const DEBOUNCE: Duration = Duration::from_millis(200);

/// How long a project waits to be read again after its reload found another writer
/// holding the lock past the wait.
pub const RETRY: Duration = Duration::from_secs(1);

/// What a queued event asks the reloader to read again.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// One project folder.
    Project(ProjectId),
    /// Every project, and the list of projects itself.
    All,
    /// Something in one project's `docs/` folder; announced, never loaded.
    Docs(ProjectId),
    /// Something in one project's `docs/release/` folder, whose `*.md` files name the project's
    /// versions: announced like a Docs change, and the project is reloaded.
    Release(ProjectId),
    /// Something in one project's `notify/` folder; announced, never loaded.
    Notify(ProjectId),
}

/// Told that files in a project's Docs changed: `Some(project)`, or `None` when
/// the platform lost events and any project's Docs may have changed.
#[derive(Clone)]
pub struct DocsSink(Arc<dyn Fn(Option<ProjectId>) + Send + Sync>);

impl DocsSink {
    pub fn new(send: impl Fn(Option<ProjectId>) + Send + Sync + 'static) -> DocsSink {
        DocsSink(Arc::new(send))
    }

    /// A sink for a caller that does not follow the Docs.
    pub fn none() -> DocsSink {
        DocsSink::new(|_| {})
    }
}

/// Holds the watch. Dropping it stops the events.
pub struct Watch {
    _watcher: Box<dyn Watcher + Send>,
}

/// Queues reloads from inside the server (after a save, or `POST /api/notify`).
/// Cheap to clone and safe to share between request handlers.
#[derive(Debug, Clone)]
pub struct Reloader {
    tx: mpsc::UnboundedSender<Target>,
}

impl Reloader {
    pub fn project(&self, id: &ProjectId) {
        let _ = self.tx.send(Target::Project(id.clone()));
    }

    pub fn all(&self) {
        let _ = self.tx.send(Target::All);
    }
}

impl Watch {
    /// Start watching `shared` (created if needed) and the reload task. The
    /// index is read once after the watch exists, so a change made during
    /// that read is queued and read again. Must be called inside a tokio runtime.
    pub fn start(
        shared: &Path,
        index: Arc<RwLock<ProjectIndex>>,
        changed: impl Into<ChangeSink>,
    ) -> Result<(Watch, Reloader), CliError> {
        Watch::start_with_docs(shared, WatchMode::Native, index, changed, DocsSink::none())
    }

    /// [`Watch::start`], also telling `docs` about changes in the projects' Docs.
    pub fn start_with_docs(
        shared: &Path,
        mode: WatchMode,
        index: Arc<RwLock<ProjectIndex>>,
        changed: impl Into<ChangeSink>,
        docs: DocsSink,
    ) -> Result<(Watch, Reloader), CliError> {
        std::fs::create_dir_all(shared).map_err(|e| watch_error(shared, e))?;
        let root = shared.canonicalize().map_err(|e| watch_error(shared, e))?;
        let (tx, rx) = mpsc::unbounded_channel::<Target>();

        let sender = tx.clone();
        let handler_root = root.clone();
        let handler = move |result: notify::Result<notify::Event>| match result {
            Ok(event) if !event.need_rescan() => {
                for path in &event.paths {
                    if let Some(target) = classify(&handler_root, path) {
                        let _ = sender.send(target);
                    }
                }
            }
            // The platform lost events: read everything again.
            _ => {
                let _ = sender.send(Target::All);
            }
        };
        let mut watcher: Box<dyn Watcher + Send> = match mode {
            WatchMode::Native => Box::new(
                RecommendedWatcher::new(handler, notify::Config::default())
                    .map_err(|e| watch_error(shared, e))?,
            ),
            WatchMode::Poll => Box::new(
                PollWatcher::new(
                    handler,
                    // The poll keeps modification times in whole seconds, so a second save
                    // within the same second is found only by comparing the contents.
                    notify::Config::default()
                        .with_poll_interval(POLL_INTERVAL)
                        .with_compare_contents(true),
                )
                .map_err(|e| watch_error(shared, e))?,
            ),
        };
        watcher
            .watch(&root, RecursiveMode::Recursive)
            .map_err(|e| watch_error(shared, e))?;

        // Reconcile completed AI work before the first snapshot is published.
        FileStore::open(&root).auto_complete_all(crate::clock::now())?;
        // Sample cards that an older release's guide left behind are archived now.
        FileStore::open(&root).guide_upgrade(crate::clock::now())?;

        {
            let mut guard = index.write().unwrap_or_else(|e| e.into_inner());
            guard.reload_all(&root)?;
            // The first read is the baseline, not a change.
            guard.take_changes();
        }
        tokio::spawn(reload_loop(rx, root, index, changed.into(), docs));
        Ok((Watch { _watcher: watcher }, Reloader { tx }))
    }
}

fn watch_error(shared: &Path, error: impl std::fmt::Display) -> CliError {
    CliError::FileError {
        action: FileAction::Read,
        file: shared.display().to_string(),
        reason: format!("Cannot watch the shared folder: {error}"),
    }
}

/// Collects targets until each one is quiet for `DEBOUNCE`, then reloads it.
async fn reload_loop(
    mut rx: mpsc::UnboundedReceiver<Target>,
    root: PathBuf,
    index: Arc<RwLock<ProjectIndex>>,
    changed: ChangeSink,
    docs: DocsSink,
) {
    let mut due: HashMap<Target, Instant> = HashMap::new();
    // The first read happened before this loop; a project it could not get at is read again.
    let first = index
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .take_retries();
    queue_retries(&mut due, first);
    let mut prints = prints::NotifyPrints::baseline(&root);
    loop {
        let next = due.values().min().copied();
        tokio::select! {
            received = rx.recv() => match received {
                Some(target) => {
                    due.insert(target, Instant::now() + DEBOUNCE);
                }
                None => break,
            },
            () = wait_until(next) => {
                let now = Instant::now();
                let ready: Vec<Target> = due
                    .iter()
                    .filter(|(_, at)| **at <= now)
                    .map(|(target, _)| target.clone())
                    .collect();
                for target in &ready {
                    due.remove(target);
                }
                for target in &ready {
                    match target {
                        Target::Docs(id) | Target::Release(id) => (docs.0)(Some(id.clone())),
                        // Lost events may have been in any project's Docs.
                        Target::All => {
                            (docs.0)(None);
                            // Announce only the summary changes that no event announced yet.
                            for id in prints.changed_since(&root) {
                                changed.send(super::notify::summaries_changed(&id));
                            }
                        }
                        Target::Notify(id) => {
                            prints.seen(&root, id);
                            changed.send(super::notify::summaries_changed(id));
                        }
                        Target::Project(_) => {}
                    }
                }
                let ready: Vec<Target> = ready
                    .into_iter()
                    .filter(|target| !matches!(target, Target::Docs(_) | Target::Notify(_)))
                    .map(|target| match target {
                        Target::Release(id) => Target::Project(id),
                        other => other,
                    })
                    .collect();
                if ready.is_empty() {
                    continue;
                }
                let root = root.clone();
                let index = index.clone();
                let changed = changed.clone();
                let retries = tokio::task::spawn_blocking(move || apply(&root, &index, &changed, &ready))
                    .await
                    .unwrap_or_default();
                queue_retries(&mut due, retries);
            }
        }
    }
}

/// Queue the projects whose reload found another writer holding the lock. A writer letting go
/// changes no file, so no event would bring them back. A reload that is already queued keeps
/// its time.
fn queue_retries(due: &mut HashMap<Target, Instant>, retries: Vec<ProjectId>) {
    let at = Instant::now() + RETRY;
    for id in retries {
        due.entry(Target::Project(id)).or_insert(at);
    }
}

async fn wait_until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

/// Reload the ready targets and announce the changes the reload found. Returns the projects
/// to read again (see [`ProjectIndex::take_retries`]).
fn apply(
    root: &Path,
    index: &RwLock<ProjectIndex>,
    changed: &ChangeSink,
    ready: &[Target],
) -> Vec<ProjectId> {
    // A canonical file save (including a direct TASK.md edit) may complete a
    // task. Reconcile before loading the version that clients will observe.
    let store = FileStore::open(root);
    if ready.contains(&Target::All) {
        if let Ok(projects) = store.projects() {
            for project in projects {
                let _ = store.auto_complete_project(&project.id, crate::clock::now());
            }
        }
    } else {
        for target in ready {
            if let Target::Project(id) = target {
                let _ = store.auto_complete_project(id, crate::clock::now());
            }
        }
    }

    let mut guard = index.write().unwrap_or_else(|e| e.into_inner());
    if ready.contains(&Target::All) {
        let _ = guard.reload_all(root);
    } else {
        for target in ready {
            if let Target::Project(id) = target {
                guard.reload_project(root, id);
            }
        }
    }
    let found = guard.take_changes();
    let retries = guard.take_retries();
    drop(guard);
    for set in found {
        changed.send(set);
    }
    retries
}

mod classify;
mod mode;
mod prints;

#[cfg(test)]
mod tests;
