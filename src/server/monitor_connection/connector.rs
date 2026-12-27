//! The connector that opens the public endpoint: Tailscale Serve.

use super::types::{Connector, OpenFuture, OpenRequest};

/// The real connector: Tailscale Serve.
pub struct RoutingConnector {
    tailscale: super::tailscale::TailscaleConnector,
}

impl RoutingConnector {
    pub fn new() -> Self {
        Self {
            tailscale: super::tailscale::TailscaleConnector::new(),
        }
    }
}

impl Default for RoutingConnector {
    fn default() -> Self {
        Self::new()
    }
}

impl Connector for RoutingConnector {
    fn open(&self, request: OpenRequest) -> OpenFuture {
        self.tailscale.open(request)
    }
}
