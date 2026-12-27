//! The built-in remote connection (Tailscale Serve): contracts, saved settings, the
//! lifecycle supervisor and the dedicated loopback entry.

mod backend;
pub mod config;
mod connector;
pub mod contracts;
pub mod devices;
mod entry;
pub mod lifecycle;
pub mod push;
mod restore;
pub mod router;
mod run;
pub mod settings;
mod start;
mod state;
pub mod tailscale;
mod types;
