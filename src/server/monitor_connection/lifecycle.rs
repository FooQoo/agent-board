//! The supervisor of the remote connection: what is saved, what is in memory,
//! and the start, change and stop transitions.
//!
//! The phone passcode lives in memory only and is never written to disk, logged or put in an
//! error message. It is shown to the PC, in a snapshot, while the connection is ready.
//! Methods that start something must run inside the server's Tokio runtime.

use std::sync::{Arc, Mutex};

use super::config::{ConfigError, ConfigStore};
use super::contracts::{ConnectionConfig, ConnectionStatus};
use super::devices::DeviceStore;
use super::push::PushStore;
use super::run::Run;
pub use super::types::*;
use crate::server::monitor_auth::passcode::Passcode;

pub(super) struct Inner {
    pub(super) config: ConnectionConfig,
    pub(super) status: ConnectionStatus,
    pub(super) url: Option<String>,
    pub(super) failure: Option<FailureCode>,
    pub(super) generation: u64,
    pub(super) run: Option<Run>,
    /// The passcode of the running connection; set once it is ready.
    pub(super) passcode: Option<Passcode>,
}

pub struct MonitorConnections {
    pub(super) store: ConfigStore,
    /// The registered phones and browsers; kept across stops and starts.
    pub(super) devices: Arc<DeviceStore>,
    /// The Web Push subscriptions of those devices and the key that identifies this board.
    pub(super) push: Arc<PushStore>,
    pub(super) connector: Arc<dyn Connector>,
    /// The server's state, given once it exists; the monitor routes read it.
    pub(super) app: std::sync::OnceLock<std::sync::Weak<crate::server::AppState>>,
    pub(super) inner: Mutex<Inner>,
}

impl MonitorConnections {
    /// Read the saved settings. An unreadable file leaves the defaults and a
    /// `config_unreadable` failure; the PC can save new settings over it.
    pub fn new(store: ConfigStore, connector: Arc<dyn Connector>) -> Arc<Self> {
        let (config, failure) = match store.load() {
            Ok(config) => (config, None),
            Err(_) => (
                ConnectionConfig::default(),
                Some(FailureCode::ConfigUnreadable),
            ),
        };
        let status = if failure.is_some() {
            ConnectionStatus::Failed
        } else {
            ConnectionStatus::Disabled
        };
        Arc::new(Self {
            devices: Arc::new(DeviceStore::open(store.data_dir())),
            push: Arc::new(PushStore::open(store.data_dir())),
            store,
            connector,
            app: std::sync::OnceLock::new(),
            inner: Mutex::new(Inner {
                config,
                status,
                url: None,
                failure,
                generation: 0,
                run: None,
                passcode: None,
            }),
        })
    }

    /// Give the supervisor the server's state. Called once, before any start.
    pub(crate) fn attach(&self, app: &Arc<crate::server::AppState>) {
        let _ = self.app.set(Arc::downgrade(app));
    }

    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Startup. When `explicit` (`--monitor tailscale`), start now and wait for the
    /// result so that a failure can end the process; otherwise restore a saved
    /// enabled setting in the background.
    pub async fn startup(
        self: &Arc<Self>,
        explicit: bool,
    ) -> Result<Option<MonitorReady>, FailureCode> {
        let waiting = {
            let mut inner = self.lock();
            if explicit {
                inner.config.enabled = true;
                inner.failure = None;
                Some(self.begin(&mut inner).map_err(|e| failure_of(&e))?)
            } else {
                if inner.config.enabled && inner.failure.is_none() {
                    self.restore(&mut inner);
                }
                None
            }
        };
        match waiting {
            Some(rx) => match rx.await {
                Ok(Ok(ready)) => Ok(Some(ready)),
                Ok(Err(code)) => Err(code),
                Err(_) => Err(FailureCode::Internal),
            },
            None => Ok(None),
        }
    }

    /// Save new settings. Nothing changes unless the save succeeds.
    pub fn update(self: &Arc<Self>, update: SettingsUpdate) -> Result<Snapshot, UpdateError> {
        let (_file, mut inner) = self.write_guard().map_err(|_| UpdateError::SaveFailed)?;
        if update.revision != inner.config.revision {
            return Err(UpdateError::Conflict);
        }
        let candidate = ConnectionConfig {
            enabled: update.enabled,
            revision: inner.config.revision + 1,
        };
        self.store
            .save(&candidate)
            .map_err(|_: ConfigError| UpdateError::SaveFailed)?;
        inner.config = candidate;
        if inner.failure == Some(FailureCode::ConfigUnreadable) {
            inner.failure = None;
        }
        let active = inner.run.is_some()
            && matches!(
                inner.status,
                ConnectionStatus::Starting
                    | ConnectionStatus::Ready
                    | ConnectionStatus::Reconnecting
            );
        if active && !inner.config.enabled {
            self.teardown(&mut inner);
        } else if inner.run.is_none() && inner.failure.is_none() {
            inner.status = ConnectionStatus::Disabled;
        }
        Ok(self.snapshot_now(&inner))
    }

    /// Start the connection. A start is an explicit request to stay on, so a disabled setting
    /// is saved as enabled first; nothing starts if that save fails.
    pub async fn start(self: &Arc<Self>) -> Result<Snapshot, StartError> {
        let (_file, mut inner) = self.write_guard().map_err(|_| StartError::SaveFailed)?;
        if inner.failure == Some(FailureCode::ConfigUnreadable) {
            return Err(StartError::SettingsUnreadable);
        }
        if !inner.config.enabled {
            let next = ConnectionConfig {
                enabled: true,
                revision: inner.config.revision + 1,
            };
            self.store.save(&next).map_err(|_| StartError::SaveFailed)?;
            inner.config = next;
        }
        drop(self.begin(&mut inner)?);
        Ok(self.snapshot_now(&inner))
    }

    pub(super) fn teardown(&self, inner: &mut Inner) {
        inner.generation += 1;
        if let Some(run) = inner.run.take() {
            run.close();
        }
        inner.passcode = None;
        inner.url = None;
        inner.failure = None;
        inner.status = ConnectionStatus::Disabled;
    }
}

/// The fixed failure reason for a start that could not begin.
pub(super) fn failure_of(_error: &StartError) -> FailureCode {
    FailureCode::Internal
}
