//! The agents a card can be handed to when its agent reached a usage limit or needs a sign-in.

use crate::domain::ProjectId;
use crate::business::store::FileStore;
use crate::runtime::scheduler::Provider;
use crate::server::AppState;
use crate::server::runs::agent::provider_for_tool;
use crate::server::runs::blockers::provider_limited_until;

/// What decides whether an agent can take the card over.
pub(super) struct Wanted<'a> {
    pub project: &'a ProjectId,
    /// The agent the card is taken away from, and the provider of its tool.
    pub from: &'a str,
    pub from_provider: Provider,
    /// The agents the card was taken away from before, which it never goes back to.
    pub left: &'a [String],
    pub now: i64,
}

/// The agents that can take the card, in ID order: live, with the execution role and a tool,
/// not the one it leaves or one it left, and with a provider that is neither the stopped one
/// (its limit or its sign-in is the reason) nor at a usage limit itself.
pub(super) fn targets(state: &AppState, files: &FileStore, wanted: &Wanted<'_>) -> Vec<String> {
    files
        .execution_agents(wanted.project)
        .into_iter()
        .filter(|agent| agent.id != wanted.from && !wanted.left.contains(&agent.id))
        .filter(|agent| {
            provider_for_tool(files.shared_dir(), agent.tool.as_deref()).is_some_and(|provider| {
                provider != wanted.from_provider
                    && provider_limited_until(state, provider, wanted.now).is_none()
            })
        })
        .map(|agent| agent.id)
        .collect()
}
