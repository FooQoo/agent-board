//! The system layer: what runs the work. It keeps the run records in `agboard.db`, decides when
//! and with which agent work runs, runs the provider's session, holds and releases what a run
//! uses, cleans up after a run, recovers a stopped run, and keeps the run log, the providers,
//! the permission table, and the interaction mode. It may read and call the business layer; the
//! business layer never uses it.

pub mod cleanup;
pub mod execution;
pub mod mode;
pub mod permissions;
pub mod providers;
pub(crate) mod recovery;
pub mod resources;
pub mod run_log;
pub mod runs;
pub mod scheduler;
pub mod store;
pub mod worktree;

pub use recovery::RecoveryRow;
