//! The run of an epic: one press of "Run epic" starts one session for the epic's cards, with one
//! agent, one worktree, one branch, and one pull request. The epic owns the run: it goes by the
//! epic's own key, so no change of a card (done, moved, archived) touches the run, its
//! worktree, or its log. Starting the run is a run operation (`server::runs::epic_start`); this
//! module holds what the run is built from and its routes.

mod api;
mod branch;
pub(in crate::server) mod brief;
pub(in crate::server) mod collect;
pub(in crate::server) mod facts;
pub(in crate::server) mod progress;
mod summary;

pub(crate) use api::{routes, view_in as epic_run_view_in};
pub(crate) use facts::{epic_card_facts, gather_from};
