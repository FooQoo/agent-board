//! Starting one server for a data directory, running it, and ending it (on a signal, or when unused).

use std::future::Future;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use tokio::sync::broadcast;

use super::idle::{Activity, IdleStop};
use super::monitor_connection::{config::ConfigStore, lifecycle::MonitorConnections};
use super::{AppState, MonitorOptions, MonitorReady, api, assets, bind, change_feed, instance};
use super::{STALE_TEMPORARY_AGE, notification_settings, preferences};
use crate::business::docs::DocsLocale;
use crate::business::store::index::ProjectIndex;
use crate::business::store::watch::{DocsSink, Watch, WatchMode};
use crate::clock::format_utc;
use crate::error::CliError;
use crate::lifecycle::LifecycleGuard;
use crate::paths::{self, ServeInfo, ServeMode};

const AUTO_LIFECYCLE_WAIT: Duration = Duration::from_secs(10);

/// What to start.
pub(crate) struct Launch<'a> {
    pub data_dir: &'a Path,
    pub watch: WatchMode,
    /// The port to listen on. An automatic server prefers it and takes a free
    /// port when it is taken; a manual one uses only it.
    pub port: u16,
    /// `Some` for a server the CLI started by itself.
    pub auto: Option<IdleStop>,
}

/// The server is up.
pub struct Ready {
    pub addr: SocketAddr,
    pub monitor: Option<MonitorReady>,
    /// Why an automatic server listens on another port than it preferred.
    pub notice: Option<String>,
    /// Whether a board page has connected since the start.
    pub board: BoardPages,
}

/// Tells whether a board page in a browser has opened an event stream since
/// the server started. A command that waits is not a board page.
#[derive(Clone)]
pub struct BoardPages(Arc<Activity>);

impl BoardPages {
    pub fn connected(&self) -> bool {
        self.0.board_seen()
    }
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// Ctrl+C, SIGTERM, or the caller's shutdown.
    Shutdown,
    /// An automatic server went unused for its idle time.
    Idle,
}

pub(crate) fn run<F: Future<Output = ()>>(
    launch: Launch<'_>,
    monitor: MonitorOptions,
    shutdown: F,
    on_ready: impl FnOnce(Ready),
) -> Result<Ended, CliError> {
    let data_dir = launch.data_dir.to_path_buf();
    let serve_path = data_dir.join("serve.json");
    let running = || {
        paths::read_serve_info_in(&data_dir)
            .filter(instance::is_serving)
            .map(|info| CliError::AlreadyServing {
                port: info.port,
                auto: info.mode == ServeMode::Auto,
            })
    };
    if let Some(error) = running() {
        return Err(error);
    }
    let lifecycle = match launch.auto {
        None => LifecycleGuard::acquire(&data_dir)?,
        Some(_) => LifecycleGuard::acquire_waiting(&data_dir, AUTO_LIFECYCLE_WAIT, running)?,
    };
    let shared = data_dir.join("shared");
    crate::business::store::io::remove_stale_temporaries(&shared, STALE_TEMPORARY_AGE);
    crate::business::store::FileStore::open(&shared).seed_unseeded_projects(crate::clock::now());
    let locale =
        DocsLocale::from_locale(&preferences::PreferencesStore::new(&data_dir).load().locale);
    crate::business::store::FileStore::open(&shared).ensure_docs_dirs(locale);
    let (listener, notice) = match launch.auto {
        None => (bind::bind_exact(launch.port)?, None),
        Some(_) => bind::bind_preferring(launch.port)?,
    };
    let addr = listener
        .local_addr()
        .map_err(|e| bind::bind_error(&e, launch.port))?;

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| internal(format!("Cannot start the server runtime: {e}")))?;
    let ended = runtime.block_on(async move {
        let listener = listener
            .set_nonblocking(true)
            .and_then(|()| tokio::net::TcpListener::from_std(listener))
            .map_err(|e| internal(format!("Cannot listen on {addr}: {e}")))?;

        // The watch exists before the first read, so a change made during the
        // read is queued and read again.
        let index = Arc::new(RwLock::new(ProjectIndex::default()));
        let changed = change_feed::ChangeFeed::new();
        let (docs_changed, _) = broadcast::channel(64);
        let docs_sender = docs_changed.clone();
        let (_watch, reloader) = Watch::start_with_docs(
            &shared,
            launch.watch,
            index.clone(),
            changed.sink(),
            DocsSink::new(move |project| {
                let _ = docs_sender.send(project);
            }),
        )?;
        let activity = Activity::new();
        let runtime = crate::system::store::RuntimeHost::open(&data_dir.join(crate::brand::DB_FILE), &shared)
            .map_err(|e| internal(format!("Cannot open the Agent Board database: {e}")))?;
        let state = Arc::new(AppState {
            port: addr.port(),
            token: assets::new_token()?,
            cli_secret: assets::new_token()?,
            shared,
            index,
            reloader,
            changed,
            monitor: MonitorConnections::new(
                ConfigStore::new(&data_dir),
                monitor.connector.clone(),
                monitor.vault.clone(),
                monitor.env.clone(),
            ),
            preferences: preferences::PreferencesStore::new(&data_dir),
            notification_settings: notification_settings::NotificationSettingsStore::new(&data_dir),
            preferences_changed: broadcast::channel(16).0,
            docs_changed,
            activity: activity.clone(),
            runtime,
            run_states: Default::default(),
            lamp: super::lamp::LampBoard::load(&data_dir),
        });
        state.monitor.attach(&state);
        super::push_delivery::start(&state, &data_dir, monitor.push_transport.clone());
        let app = api::router(state.clone());

        let explicit = monitor.explicit;
        let monitor_ready = match state.monitor.startup(explicit).await {
            Ok(ready) => ready.filter(|_| explicit),
            Err(code) => {
                state.monitor.shutdown();
                return Err(internal(format!(
                    "The ngrok connection could not be started ({}).",
                    code.as_str()
                )));
            }
        };
        let (runtime_stop, runtime_rx) = tokio::sync::watch::channel(false);
        let _runtime_worker = crate::system::execution::spawn_runtime_worker(
            state.runtime.clone(),
            state.shared.clone(),
            data_dir.join(crate::id_name!("-logs")),
            runtime_rx,
        );
        let pid = std::process::id();
        let auto = Arc::new(AtomicBool::new(launch.auto.is_some()));
        if launch.auto.is_some() {
            switch_to_manual_on_signal(auto.clone(), serve_path.clone(), pid);
            count_changes_as_use(&state);
        }
        super::lamp::spawn_prune(&state);
        super::run_state_sweep::spawn(&state);
        super::stale_runs::release_stale_runs(&state);
        super::worktree_sweep::spawn(&state);
        super::api::request_implement::sweep_implementations(&state);
        super::api::request_plan_end::sweep_plan_ends(&state);
        super::api::plan_answers::sweep_plan_answers(&state);
        super::api::run_answers::sweep_run_answers(&state);
        // Before `serve.json`, so a command that finds the server also finds its secret. Without
        // the file, only `message send --plan` is unavailable.
        let _ = super::cli_secret::publish(&data_dir, &state.cli_secret);
        paths::write_serve_info_in(
            &data_dir,
            &ServeInfo {
                pid,
                port: addr.port(),
                started_at: format_utc(crate::clock::now()),
                mode: if launch.auto.is_some() {
                    ServeMode::Auto
                } else {
                    ServeMode::Manual
                },
                idle_timeout_seconds: launch.auto.map(|idle| idle.timeout.as_secs()),
            },
        );
        on_ready(Ready {
            addr,
            monitor: monitor_ready,
            notice,
            board: BoardPages(activity.clone()),
        });
        let idle_stop = wait_until_unused(&state, launch.auto, auto, &serve_path, pid);
        let result = tokio::select! {
            served = async { axum::serve(listener, app).await } => {
                served.map(|()| Ended::Shutdown).map_err(|e| internal(format!("The server stopped: {e}")))
            }
            () = shutdown => Ok(Ended::Shutdown),
            () = idle_stop => Ok(Ended::Idle),
        };
        let _ = runtime_stop.send(true);
        state.monitor.shutdown();
        instance::remove_serve_info_of(&serve_path, pid);
        super::cli_secret::remove_of(&data_dir, &state.cli_secret);
        state.lamp.save(&data_dir);
        result
    });
    runtime.shutdown_timeout(Duration::from_secs(3));
    drop(lifecycle);
    ended
}

/// Complete once an automatic server has gone unused for its idle time, after
/// removing `serve.json`, so that a new command starts a new server. A manual
/// server, or one switched to manual, never completes.
async fn wait_until_unused(
    state: &Arc<AppState>,
    idle: Option<IdleStop>,
    auto: Arc<AtomicBool>,
    serve_path: &Path,
    pid: u32,
) {
    let Some(idle) = idle else {
        return std::future::pending().await;
    };
    let mut ticks = tokio::time::interval(idle.check_every);
    loop {
        ticks.tick().await;
        if !auto.load(Ordering::SeqCst) {
            return std::future::pending().await;
        }
        let busy = state.monitor.is_active();
        if state
            .activity
            .decide_stop(Instant::now(), idle.timeout, busy)
        {
            instance::remove_serve_info_of(serve_path, pid);
            return;
        }
    }
}

/// When `agboard serve -d` asks while this server runs, stop counting idle
/// time and record the server as manual.
fn switch_to_manual_on_signal(auto: Arc<AtomicBool>, serve_path: std::path::PathBuf, pid: u32) {
    use crate::foundation::process::control::{self, Request};
    let Ok(mut user) = control::listen(Request::Manual) else {
        return;
    };
    tokio::spawn(async move {
        while user.recv().await.is_some() {
            auto.store(false, Ordering::SeqCst);
            instance::mark_manual(&serve_path, pid);
        }
    });
}

/// A change the watcher saw, in the board or in the Docs, is use: an agent that
/// edits files directly keeps the server running for automatic Done.
fn count_changes_as_use(state: &Arc<AppState>) {
    let mut board = state.changed.subscribe();
    let activity = state.activity.clone();
    tokio::spawn(async move {
        while !matches!(board.recv().await, Err(broadcast::error::RecvError::Closed)) {
            activity.touch();
        }
    });
    let mut docs = state.docs_changed.subscribe();
    let activity = state.activity.clone();
    tokio::spawn(async move {
        while !matches!(docs.recv().await, Err(broadcast::error::RecvError::Closed)) {
            activity.touch();
        }
    });
}

fn internal(reason: String) -> CliError {
    CliError::DatabaseError { reason }
}
