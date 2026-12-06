//! The deny list of the board's policy, applied to a shell command: the one match of the deny
//! rules, inside the sandbox and outside it. Inside the sandbox it is the only check: everything
//! it does not match is allowed. Outside it a command must also be one listed command.

use super::split::split;
use crate::runtime::scheduler::claude_policy::{UserPolicy, bash_rule_matches, deny_rules};

/// Whether one of the deny rules matches `command`: as written, with its quotes taken off, or
/// any of the commands it chains, pipes into, or substitutes. A command that cannot be split
/// (it ends inside a quote) is matched as written.
pub(super) fn denied(user: &UserPolicy, command: &str) -> bool {
    let rules = deny_rules(user);
    let hit = |text: &str| rules.iter().any(|rule| bash_rule_matches(rule, text));
    if hit(command.trim()) {
        return true;
    }
    split(command)
        .is_some_and(|parts| hit(&parts.flat) || parts.segments.iter().any(|segment| hit(segment)))
}
