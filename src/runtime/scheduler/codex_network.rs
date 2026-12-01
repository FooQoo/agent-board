//! Whether a Codex execution session may reach the network, which is what lets it push its
//! branch and use `gh`.
//!
//! Codex's `workspace-write` sandbox has no network. `sandbox_workspace_write.network_access`
//! opens it, as a `-c` flag of the Codex CLI that our own agent starts. Inside it git and `gh` find the user's credentials (the
//! keychain helper, the `gh` keyring, the ssh agent) with no further setting.
//!
//! Codex cannot limit the hosts, and its execpolicy rules, the only deny list, are read from
//! the user's own Codex home, never per session. So a Codex session's first message has it push
//! and open the pull request but never merge, and the policy file can close the network with
//! `"codexPublish": false` (or `"publish": false`). Planning sessions never get it.

use super::claude_policy::{self, UserPolicy};
use crate::runtime::SessionPhase;

pub(super) const FLAG: &str = "sandbox_workspace_write.network_access=true";

/// Whether the policy opens the network of a session in `phase`.
pub fn allowed(policy: &UserPolicy, phase: SessionPhase) -> bool {
    phase == SessionPhase::Execution && policy.publish && policy.codex_publish
}

/// Whether the network of a session in `phase` is open under the user's policy file.
pub fn enabled(phase: SessionPhase) -> bool {
    allowed(&claude_policy::current_user_policy(), phase)
}

/// The `-c` flags of a Codex launch: none when the network stays closed.
pub fn exec_flags(phase: SessionPhase) -> Vec<String> {
    if enabled(phase) {
        vec!["-c".into(), FLAG.into()]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_execution_session_gets_the_network_unless_a_switch_is_off() {
        let on = UserPolicy::default();
        assert!(allowed(&on, SessionPhase::Execution));
        assert!(!allowed(&on, SessionPhase::Planning));
        let publish_off = UserPolicy {
            publish: false,
            ..on.clone()
        };
        assert!(!allowed(&publish_off, SessionPhase::Execution));
        let codex_off = UserPolicy {
            codex_publish: false,
            ..on.clone()
        };
        assert!(!allowed(&codex_off, SessionPhase::Execution));
    }
}
