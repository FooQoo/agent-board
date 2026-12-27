//! The test cases of the rules: every rule in the registry needs at least one
//! case that triggers it and one that does not (`tests::every_rule_has_cases`).
//! Add your rule's cases here.

use super::test_support::{Scenario, progress_with};

/// One case: whether the rule gives a reminder for the scenario.
pub struct Case {
    pub rule: &'static str,
    pub name: &'static str,
    pub triggers: bool,
    pub scenario: Scenario,
}

pub(super) fn case(
    rule: &'static str,
    name: &'static str,
    triggers: bool,
    scenario: Scenario,
) -> Case {
    Case {
        rule,
        name,
        triggers,
        scenario,
    }
}

pub fn all() -> Vec<Case> {
    let mut cases = Vec::new();
    // final-result
    cases.extend([
        case(
            "final-result",
            "a task with all conditions met and no final result",
            true,
            Scenario::state(progress_with(false, &[7])),
        ),
        case(
            "final-result",
            "no task lacks a final result",
            false,
            Scenario::state(progress_with(false, &[])),
        ),
    ]);
    cases.extend(super::cases_state::all());
    cases.extend(super::cases_lane::all());
    cases
}
