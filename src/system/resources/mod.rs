//! What a run holds while it is queued or running, and the one place each holding is allocated
//! and released.
//!
//! A run started by the board holds four resources:
//!
//! - [`slot`]: a session slot of its agent, as a dispatch in `scheduler_dispatches`.
//! - [`reservation`]: its workspace, as a reservation in `scheduler_workspaces`.
//! - [`connection`]: the connection its session works under, as a record in
//!   `.internal/connections.json`.
//! - [`worktree`]: its card's worktree, marked in use in `board_worktrees`.
//!
//! Each module has an `allocate` and a `release`, and no other code writes that resource. A
//! release names what it releases with a value of the module's own enum, so every way a
//! resource is let go is listed in one place. Every release works from the stored records
//! alone: nothing is kept in memory, so a release after a restart of the server finds the same
//! holding the allocation made.
//!
//! The four do not share a trait. The slot, the reservation, and the worktree are rows that
//! change inside the caller's database transaction; the connection is a record in a file of
//! the project, written under the project lock. Their calls only have the same names and the
//! same shape.

pub(crate) mod connection;
pub(crate) mod reservation;
pub(crate) mod slot;
pub(crate) mod worktree;

pub use connection::RunConnections;

#[cfg(test)]
mod tests;
