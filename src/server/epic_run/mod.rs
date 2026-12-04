//! The run of an epic: one press of "Run epic" starts one session for the epic's cards, with one
//! agent, one worktree, one branch, and one pull request. The epic owns the run: it goes by the
//! epic's own key, so no change of a card (done, moved, archived) touches the run, its
//! worktree, or its log.

mod api;
mod branch;
mod brief;
mod collect;
mod facts;
mod fate;
mod progress;
mod start;
mod summary;

pub(crate) use api::{routes, view_in as epic_run_view_in};
pub(crate) use facts::{epic_card_facts, gather_from};
pub(crate) use fate::{EpicFate, epic_fate, run_settled};
pub(crate) use start::{Ask, StartFail, start as start_run};
