//! Whether a Codex execution session may reach the network, which is what lets it push its
//! branch and use `gh`.
//!
//! Codex's `workspace-write` sandbox has no network. `sandbox_workspace_write.network_access`
//! opens it, for `codex exec` as a `-c` flag and for the app-server in the `config` of
//! `thread/start` and `thread/resume`. Inside it git and `gh` find the user's credentials (the
//! keychain helper, the `gh` keyring, the ssh agent) with no further setting.
//!
//! Codex cannot limit the hosts, and its execpolicy rules, the only deny list, are read from
//! the user's own Codex home, never per session. So a Codex session's first message has it push
//! and open the pull request but never merge, and the policy file can close the network with
//! `"codexPublish": false` (or `"publish": false`). Planning sessions never get it.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::claude_policy::{self, UserPolicy};
use crate::rap::SessionPhase;

pub(super) const FLAG: &str = "sandbox_workspace_write.network_access=true";

/// Whether the policy opens the network of a session in `phase`.
pub fn allowed(policy: &UserPolicy, phase: SessionPhase) -> bool {
    phase == SessionPhase::Execution && policy.publish && policy.codex_publish
}

/// Whether the network of a session in `phase` is open under the user's policy file.
pub fn enabled(phase: SessionPhase) -> bool {
    allowed(&claude_policy::current_user_policy(), phase)
}

/// The `-c` flags of a `codex exec` launch: none when the network stays closed.
pub fn exec_flags(phase: SessionPhase) -> Vec<String> {
    if enabled(phase) {
        vec!["-c".into(), FLAG.into()]
    } else {
        Vec::new()
    }
}

/// The `config` of an app-server `thread/start` or `thread/resume`: the writable roots and,
/// when the network is open, `network_access`. `Null` when there is nothing to set.
pub fn live_config(phase: SessionPhase, roots: &[PathBuf]) -> Value {
    let mut section = serde_json::Map::new();
    if !roots.is_empty() {
        section.insert("writable_roots".into(), json!(roots));
    }
    if enabled(phase) {
        section.insert("network_access".into(), json!(true));
    }
    if section.is_empty() {
        Value::Null
    } else {
        json!({ "sandbox_workspace_write": section })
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

    #[test]
    fn the_live_config_carries_the_roots_and_the_network_only_when_set() {
        let roots = [PathBuf::from("/g/objects")];
        crate::rap::scheduler::claude_policy::tests::set_user_policy(Some(UserPolicy {
            codex_publish: false,
            ..UserPolicy::default()
        }));
        let off = live_config(SessionPhase::Execution, &roots);
        assert_eq!(
            off,
            json!({"sandbox_workspace_write": {"writable_roots": ["/g/objects"]}})
        );
        assert_eq!(live_config(SessionPhase::Execution, &[]), Value::Null);
        crate::rap::scheduler::claude_policy::tests::set_user_policy(None);
        let on = live_config(SessionPhase::Execution, &roots);
        assert_eq!(on["sandbox_workspace_write"]["network_access"], true);
        assert_eq!(
            on["sandbox_workspace_write"]["writable_roots"][0],
            "/g/objects"
        );
        assert_eq!(
            live_config(SessionPhase::Execution, &[]),
            json!({"sandbox_workspace_write": {"network_access": true}})
        );
        assert_eq!(live_config(SessionPhase::Planning, &[]), Value::Null);
        crate::rap::scheduler::claude_policy::tests::set_user_policy(None);
    }
}
