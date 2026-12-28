//! Restoring the saved connection when the server starts.

use std::sync::Arc;

use super::contracts::ConnectionStatus;
use super::lifecycle::{Inner, MonitorConnections, failure_of};
use super::types::Snapshot;

impl MonitorConnections {
    /// Start the saved connection. A failure is shown on the PC, not fatal.
    pub(super) fn restore(self: &Arc<Self>, inner: &mut Inner) {
        if let Err(e) = self.begin(inner).map(drop) {
            inner.status = ConnectionStatus::Failed;
            inner.failure = Some(failure_of(&e));
        }
    }

    /// Stop the connection, forget any pending start, and save `enabled: false`.
    pub fn stop(self: &Arc<Self>) -> Snapshot {
        // Without the file lock the connection is still stopped, but nothing is saved.
        let (file, mut inner) = match self.write_guard() {
            Ok((file, inner)) => (Some(file), inner),
            Err(_) => (None, self.lock()),
        };
        self.teardown(&mut inner);
        if inner.config.enabled && file.is_some() {
            let mut next = inner.config.clone();
            next.enabled = false;
            next.revision += 1;
            if self.store.save(&next).is_ok() {
                inner.config = next;
            }
        }
        inner.status = ConnectionStatus::Disabled;
        self.snapshot_now(&inner)
    }

    /// Whether the connection is up or on its way up: the server is in use for as long as it is.
    pub(crate) fn is_active(&self) -> bool {
        matches!(
            self.lock().status,
            ConnectionStatus::Starting
                | ConnectionStatus::Ready
                | ConnectionStatus::Reconnecting
                | ConnectionStatus::Stopping
        )
    }

    /// Close everything without touching the saved settings (server exit, rollback).
    pub fn shutdown(&self) {
        let mut inner = self.lock();
        self.teardown(&mut inner);
        inner.status = ConnectionStatus::Disabled;
    }
}
