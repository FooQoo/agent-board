//! The differences between the hand-written drivers and our agents that are accepted. Each
//! has the provider and the scenarios it applies to and a reason; a rule without a reason, or
//! for a scenario that has no fixture, fails the suite. Everything not listed here is a
//! failure of the parity suite.

use super::run::Outcome;
use crate::rap::scheduler::Provider;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum What {
    /// The status events that mark a turn carry other names.
    StatusLabels,
    /// A failed turn is counted as an ended turn by the legacy reader only.
    FailedTurnNotCounted,
    /// The legacy log shows one failure twice.
    DuplicateFailure,
    /// The agent chooses the id of a new session; the legacy reader takes the CLI's.
    ChosenSessionId,
    /// The legacy reader does not know the failure as a usage limit.
    UsageLimitGap,
    /// A cancelled turn ends as a stop reason, not as the CLI's echo and an error.
    CancelledTurn,
    /// After a turn with a denied request, the client starts one more turn that tells the
    /// agent what was denied; the recording ends before that turn does.
    DenialFollowUp,
}

pub(super) struct Rule {
    pub provider: Provider,
    /// A scenario of the fixtures, or `*` for all of the provider's.
    pub scenario: &'static str,
    pub what: What,
    pub reason: &'static str,
}

pub(super) const RULES: &[Rule] = &[
    Rule {
        provider: Provider::ClaudeCode,
        scenario: "*",
        what: What::StatusLabels,
        reason: "Claude's own log marks the CLI's init and result lines as Started and Ended, which the conversation view shows as status rows; the ACP log marks each turn as TurnStarted and TurnEnded, which the view hides and reads as working or idle, as it does for Codex.",
    },
    Rule {
        provider: Provider::ClaudeCode,
        scenario: "*",
        what: What::ChosenSessionId,
        reason: "A new Claude session gets its id from the agent (--session-id) because the CLI only reports its own once the first message is in; the id is saved and resumed like any other. A resumed session keeps its id, and that is compared.",
    },
    Rule {
        provider: Provider::ClaudeCode,
        scenario: "usage-limit",
        what: What::FailedTurnNotCounted,
        reason: "A turn that failed on the usage limit ends the ACP session as a failed run (the run is queued for later); the legacy reader counted the CLI's result line as an ended turn.",
    },
    Rule {
        provider: Provider::Codex,
        scenario: "usage-limit",
        what: What::FailedTurnNotCounted,
        reason: "A turn that failed on the usage limit ends the ACP session as a failed run (the run is queued for later); the legacy reader counted every turn/completed as an ended turn.",
    },
    Rule {
        provider: Provider::Codex,
        scenario: "usage-limit",
        what: What::DuplicateFailure,
        reason: "Codex prints the failure twice, as an error notification and in the failed turn/completed; the ACP reply of the prompt carries it once.",
    },
    Rule {
        provider: Provider::Codex,
        scenario: "usage-limit",
        what: What::UsageLimitGap,
        reason: "The legacy live reader only knows the turn.failed event of `codex exec`, so a usage limit in the app-server was never a rate limit for it; the agent reports it, which is the intended fix.",
    },
    Rule {
        provider: Provider::ClaudeCode,
        scenario: "cancel-mid-turn",
        what: What::CancelledTurn,
        reason: "After an interrupt Claude prints the interruption as a note and a result that is an error; over ACP the turn ends with the stop reason cancelled, which the log shows as the end of the turn, not as an error.",
    },
    Rule {
        provider: Provider::ClaudeCode,
        scenario: "denied-command",
        what: What::DenialFollowUp,
        reason: "The board's ACP client tells an agent what it denied and what it may run instead in one more turn, so an agent that ended its turn on the denial can carry on; the CLI driver has no such turn, and the recording ends as that turn starts.",
    },
];

fn allowed(provider: Provider, scenario: &str, what: What) -> bool {
    RULES.iter().any(|rule| {
        rule.provider == provider
            && rule.what == what
            && (rule.scenario == "*" || rule.scenario == scenario)
    })
}

pub(super) fn events(
    provider: Provider,
    scenario: &str,
    legacy: &mut Vec<String>,
    adapter: &mut Vec<String>,
) {
    if allowed(provider, scenario, What::StatusLabels) {
        for line in legacy.iter_mut() {
            match line.as_str() {
                "Status | Started" => *line = "Status | TurnStarted".into(),
                "Status | Ended" => *line = "Status | TurnEnded".into(),
                _ => {}
            }
        }
    }
    if allowed(provider, scenario, What::CancelledTurn) {
        legacy.retain(|line| !line.starts_with("UserNote | text=[Request interrupted"));
        for line in legacy.iter_mut().filter(|l| *l == "Status | Error") {
            *line = "Status | TurnEnded".into();
        }
    }
    if allowed(provider, scenario, What::DuplicateFailure) {
        legacy.dedup_by(|a, b| a == "Status | Error" && b == "Status | Error");
    }
    if allowed(provider, scenario, What::DenialFollowUp)
        && adapter
            .last()
            .is_some_and(|line| line == "Status | TurnStarted")
        && adapter.len() > legacy.len()
    {
        adapter.pop();
    }
}

pub(super) fn turns_differ(
    provider: Provider,
    scenario: &str,
    legacy: &Outcome,
    adapter: &Outcome,
) -> bool {
    legacy.turns_ended != adapter.turns_ended
        && !allowed(provider, scenario, What::FailedTurnNotCounted)
}

pub(super) fn session_differs(
    provider: Provider,
    scenario: &str,
    resumed: bool,
    legacy: &Outcome,
    adapter: &Outcome,
) -> bool {
    if legacy.session == adapter.session {
        return false;
    }
    let both = legacy.session.is_some() && adapter.session.is_some();
    !(both && !resumed && allowed(provider, scenario, What::ChosenSessionId))
}

pub(super) fn limit_differs(
    provider: Provider,
    scenario: &str,
    legacy: &Outcome,
    adapter: &Outcome,
) -> bool {
    legacy.rate_limited != adapter.rate_limited
        && !(adapter.rate_limited && allowed(provider, scenario, What::UsageLimitGap))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_allowance_has_a_reason_and_names_a_fixture() {
        let manifest = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/acp/manifest.json"),
        )
        .unwrap();
        for rule in RULES {
            assert!(
                rule.reason.trim().len() > 20,
                "{:?} {:?}: the reason is empty or too short",
                rule.provider,
                rule.what
            );
            if rule.scenario != "*" {
                assert!(
                    manifest.contains(&format!("\"scenario\": \"{}\"", rule.scenario)),
                    "{}: no fixture has this scenario",
                    rule.scenario
                );
            }
        }
    }
}
