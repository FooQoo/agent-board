//! The run state of a card, derived from the scheduler's facts.
//!
//! `crate::domain::derive_run_state` is the rule. This module reads the facts from `agboard.db`
//! (`facts`) and puts the derived state on the views callers read (`overlay`). The server keeps
//! the result of a sweep; a command line process reads the database itself, read-only, and falls
//! back to the stored state when it cannot.

mod facts;
mod overlay;
mod request;
pub mod view;

pub use facts::{CardKey, EpicKey, open_read_only, read_epic_run_keys, read_facts, run_of_card};
pub use overlay::{
    STALL_MINUTES_VAR, apply, card_facts, derive, is_board_managed, overlay_tasks, stall_secs,
};
pub use request::request_run_state;

#[cfg(test)]
mod facts_tests;
