//! The state the supervisor reports, and the saved settings it takes in from the command line.

use std::sync::Arc;

use super::config::ConfigError;
use super::contracts::{ConnectionStatus, PublicOrigin};
use super::lifecycle::{Inner, MonitorConnections};
use super::types::Settings;
use super::types::Snapshot;
use super::types::{FailureCode, Provider};

impl MonitorConnections {
    /// The current state.
    pub async fn snapshot(self: &Arc<Self>) -> Snapshot {
        self.snapshot_now(&self.synced())
    }

    pub(super) fn snapshot_now(&self, inner: &Inner) -> Snapshot {
        snapshot_of(inner)
    }

    /// Take in settings saved from the command line (`agboard setup remote`, `agboard setup`),
    /// which write the file without going through this server. They always move the revision
    /// forward, so a file whose revision is not the one held here is newer. A connection that is
    /// up is left alone; the new settings apply to the next start. An unreadable file is ignored.
    pub(super) fn synced(&self) -> std::sync::MutexGuard<'_, Inner> {
        let mut inner = self.lock();
        self.sync_locked(&mut inner);
        inner
    }

    /// The lock on the settings file and then the state, taken in that order, with the state
    /// brought up to date. Whoever changes the saved settings holds both until it has saved.
    pub(super) fn write_guard(
        &self,
    ) -> Result<(super::config::ConfigLock, std::sync::MutexGuard<'_, Inner>), ConfigError> {
        let file = self.store.lock()?;
        Ok((file, self.synced()))
    }

    /// The file is read while the state is locked, so a read that is older than a save made here
    /// can never replace it.
    fn sync_locked(&self, inner: &mut Inner) {
        let Ok(file) = self.store.load() else {
            return;
        };
        if file.revision == inner.config.revision {
            return;
        }
        inner.config = file;
        if inner.failure == Some(FailureCode::ConfigUnreadable) {
            inner.failure = None;
        }
        if inner.run.is_none() && inner.failure.is_none() {
            inner.status = ConnectionStatus::Disabled;
        }
    }

    /// The public address while the entrance is up (the connection is ready), else `None`.
    pub fn public_origin(&self) -> Option<PublicOrigin> {
        let inner = self.lock();
        if inner.status != ConnectionStatus::Ready {
            return None;
        }
        PublicOrigin::parse(inner.url.as_deref()?).ok()
    }
}

fn snapshot_of(inner: &Inner) -> Snapshot {
    Snapshot {
        status: inner.status,
        url: inner.url.clone(),
        revision: inner.config.revision,
        settings: Settings {
            enabled: inner.config.enabled,
            provider: Provider::Tailscale,
        },
        failure: inner.failure,
        active_provider: matches!(
            inner.status,
            ConnectionStatus::Starting | ConnectionStatus::Ready | ConnectionStatus::Reconnecting
        )
        .then_some(Provider::Tailscale),
        // Only a connection that is up has a passcode worth showing.
        passcode: inner
            .passcode
            .clone()
            .filter(|_| inner.status == ConnectionStatus::Ready && inner.run.is_some()),
    }
}
