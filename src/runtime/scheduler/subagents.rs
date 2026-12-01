//! Codex's subagents: on only for an epic's parent session, off for every other session.
//! The board asks for them in the brief itself, so a session that resumes keeps them. Codex has
//! them on by default (`multi_agent`), and a user's global skills use them to work in parallel,
//! which makes the usage and the behavior of an ordinary card unpredictable.

use super::claude_policy;
use super::runner::LaunchRequest;

/// The first line of the brief of a session that does an epic's cards with subagents. A Codex
/// session reads it as the request to turn `multi_agent_v2` on.
pub const SUBAGENTS_MARKER: &str = "<!-- agboard:subagents -->";

/// The `-c` flag that turns on Codex's subagents.
pub(super) const CODEX_SUBAGENTS: &str = "features.multi_agent_v2=true";

/// The `-c` flags that turn Codex's subagents off, under both of the names the feature has.
const CODEX_SUBAGENTS_OFF: [&str; 2] = [
    "features.multi_agent=false",
    "features.multi_agent_v2=false",
];

/// The `-c` flag pairs that set Codex's subagents for a session: on for an epic's parent
/// session, off otherwise, unless `"codexSubagents": true` in the policy file leaves them to
/// Codex's own setting.
pub(super) fn codex_flags(request: &LaunchRequest) -> Vec<String> {
    flags_for(
        request.wants_subagents(),
        claude_policy::current_user_policy().codex_subagents,
    )
}

fn flags_for(epic_parent: bool, policy_allows: bool) -> Vec<String> {
    let settings: Vec<&str> = if epic_parent {
        vec![CODEX_SUBAGENTS]
    } else if policy_allows {
        Vec::new()
    } else {
        CODEX_SUBAGENTS_OFF.to_vec()
    };
    settings
        .into_iter()
        .flat_map(|setting| ["-c".to_owned(), setting.to_owned()])
        .collect()
}

impl LaunchRequest {
    /// Whether the session's brief asks for subagents (see [`SUBAGENTS_MARKER`]).
    pub fn wants_subagents(&self) -> bool {
        self.contract_document
            .as_deref()
            .is_some_and(|brief| brief.starts_with(SUBAGENTS_MARKER.as_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(flags: &[String]) -> Vec<&str> {
        flags
            .iter()
            .skip(1)
            .step_by(2)
            .map(String::as_str)
            .collect()
    }

    #[test]
    fn subagents_are_off_unless_an_epic_parent_or_the_policy_allows_them() {
        assert_eq!(settings(&flags_for(false, false)), CODEX_SUBAGENTS_OFF);
        assert_eq!(settings(&flags_for(true, false)), [CODEX_SUBAGENTS]);
        assert_eq!(settings(&flags_for(true, true)), [CODEX_SUBAGENTS]);
        assert!(flags_for(false, true).is_empty());
    }
}
