//! The run state of a card, derived from the scheduler's facts.
//!
//! `crate::domain::derive_run_state` is the rule and `crate::domain::shown_state` says which state a
//! card shows. This module reads the facts from `agboard.db` (`facts`), derives every card's state
//! with one function (`derive_cards`), and puts it on the views callers read (`apply_states`). The
//! server keeps the result of a sweep; a command line process reads the database itself,
//! read-only, and falls back to the stored state when it cannot. The session limit of an agent is
//! read in one place too (`agent_full`), for the scheduler and for the run state alike.

mod facts;
mod overlay;
mod report;
mod request;
pub mod view;

pub use facts::{
    AgentLimit, CardKey, EpicKey, SlotKind, agent_full, open_read_only, read_epic_run_keys,
    read_facts, run_of_card, starting_agent,
};
pub use overlay::{
    STALL_MINUTES_VAR, apply, apply_states, card_facts, derive, derive_cards, is_board_managed,
    overlay_tasks, stall_secs,
};
pub use report::report;
pub use request::request_run_state;

#[cfg(test)]
mod facts_tests;
#[cfg(test)]
mod slots_tests;
