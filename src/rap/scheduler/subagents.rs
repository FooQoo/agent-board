//! Codex's subagents (`multi_agent_v2`, stable but off by default) for an epic's parent session.
//! The board asks for them in the brief itself, so a session that resumes keeps them.

use super::runner::LaunchRequest;

/// The first line of the brief of a session that does an epic's cards with subagents. A Codex
/// session reads it as the request to turn `multi_agent_v2` on.
pub const SUBAGENTS_MARKER: &str = "<!-- rap:subagents -->";

/// The `-c` flag that turns on Codex's subagents.
pub(super) const CODEX_SUBAGENTS: &str = "features.multi_agent_v2=true";

impl LaunchRequest {
    /// Whether the session's brief asks for subagents (see [`SUBAGENTS_MARKER`]).
    pub fn wants_subagents(&self) -> bool {
        self.contract_document
            .as_deref()
            .is_some_and(|brief| brief.starts_with(SUBAGENTS_MARKER.as_bytes()))
    }
}
