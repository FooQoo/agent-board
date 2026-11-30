//! The run of an epic: one press of "Run now" starts one parent session for the epic's cards, in
//! the order the epic sets, with one agent, one worktree, one branch, and one pull request.

mod api;
mod brief;
mod facts;
mod start;

pub(crate) use api::routes;
