//! Lamp: the status board of the coding agents' chats (Claude Code, Codex). What the board knows
//! and how events change it. No I/O and no clock: the caller passes the time in.
//!
//! Only a chat's name, its folder, a tool name, a subagent type, and the state reach the board;
//! prompts, commands, and answers have no field here.

mod board;
mod event;

pub use board::{Board, SUBAGENT_QUIET_MS, Snapshot};
pub use event::{Event, Reason, State, Subagent, SubagentStatus};
