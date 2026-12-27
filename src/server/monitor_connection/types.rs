//! Plain types of the remote connection: the connector interface, the API snapshot and the
//! error enums.

use std::any::Any;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde::Serialize;
use url::Url;

pub use super::connector::RoutingConnector;
use super::contracts::{ConnectionStatus, PublicOrigin};
use crate::server::monitor_auth::passcode::Passcode;

/// Short, fixed reasons a start can fail. Safe to show and to log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureCode {
    PublicUrlInvalid,
    Internal,
    ConfigUnreadable,
    ConfigInvalid,
    /// Tailscale is chosen but its command-line tool was not found.
    TailscaleNotInstalled,
    /// Tailscale is installed but not running or not logged in.
    TailscaleNotLoggedIn,
    /// HTTPS certificates are not enabled for the tailnet, so there is no `ts.net` address.
    TailscaleHttpsDisabled,
    /// `tailscale serve` did not accept the entrance.
    TailscaleServeFailed,
    /// Another program already serves HTTPS on port 443 of this tailnet name.
    TailscaleServeBusy,
}

impl FailureCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PublicUrlInvalid => "public_url_invalid",
            Self::Internal => "internal",
            Self::ConfigUnreadable => "config_unreadable",
            Self::ConfigInvalid => "config_invalid",
            Self::TailscaleNotInstalled => "tailscale_not_installed",
            Self::TailscaleNotLoggedIn => "tailscale_not_logged_in",
            Self::TailscaleHttpsDisabled => "tailscale_https_disabled",
            Self::TailscaleServeFailed => "tailscale_serve_failed",
            Self::TailscaleServeBusy => "tailscale_serve_busy",
        }
    }
}

/// What the connector needs: the loopback backend the entrance forwards to.
pub struct OpenRequest {
    pub backend: Url,
}

/// An open tunnel. Dropping `keep_alive` closes it.
pub struct OpenedTunnel {
    pub public: PublicOrigin,
    pub keep_alive: Box<dyn Any + Send>,
}

#[derive(Debug)]
pub struct OpenFailure {
    pub code: FailureCode,
}

pub type OpenFuture = Pin<Box<dyn Future<Output = Result<OpenedTunnel, OpenFailure>> + Send>>;

/// Opens the public endpoint. The real one uses Tailscale Serve; tests use a mock
/// so that nothing reaches the network.
pub trait Connector: Send + Sync {
    fn open(&self, request: OpenRequest) -> OpenFuture;
}

/// How the built-in monitor connection is set up for one run.
#[derive(Clone)]
pub struct MonitorOptions {
    /// `--monitor tailscale` was given on the command line. The run must then start the
    /// connection before it announces itself and fails if it cannot.
    pub explicit: bool,
    /// Opens the public endpoint. Tests replace it so nothing reaches the network.
    pub connector: Arc<dyn Connector>,
    /// Posts Web Push messages to the push services. Tests replace it so nothing reaches one.
    pub push_transport: Arc<dyn crate::server::push_delivery::PushTransport>,
}

impl MonitorOptions {
    /// The real Tailscale connector and push transport.
    pub fn new(explicit: bool) -> Self {
        Self {
            explicit,
            connector: Arc::new(RoutingConnector::new()),
            push_transport: Arc::new(crate::server::push_delivery::HttpTransport::new()),
        }
    }
}

/// What a monitor started on the command line reports once it is ready: the
/// public URL and the passcode of this start, for the PC to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorReady {
    pub url: String,
    pub passcode: Passcode,
}

/// What `GET /api/monitor-connections` returns: nothing secret.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub status: ConnectionStatus,
    pub url: Option<String>,
    pub revision: u64,
    pub settings: Settings,
    pub failure: Option<FailureCode>,
    /// The provider of the connection that is starting, ready or reconnecting; `null` when none
    /// is running. Tailscale is the only one.
    pub active_provider: Option<Provider>,
    /// The passcode of the running connection, for the PC to show. Present only
    /// while the status is `ready`; a stopped or failed connection has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passcode: Option<Passcode>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub enabled: bool,
    /// Always Tailscale; kept in the status so that the page reads one shape.
    pub provider: Provider,
}

/// How the phone reaches the board. Tailscale Serve is the only way.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Tailscale,
}

/// A settings change from the PC. `revision` is the one the PC last saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsUpdate {
    pub enabled: bool,
    pub revision: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum UpdateError {
    Conflict,
    SaveFailed,
}

#[derive(Debug, PartialEq, Eq)]
pub enum StartError {
    /// The saved settings file could not be read; save the settings first.
    SettingsUnreadable,
    /// The enabled setting could not be saved, so nothing was started.
    SaveFailed,
    Internal,
}
