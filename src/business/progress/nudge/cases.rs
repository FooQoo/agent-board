//! The test cases of the rules: every rule in the registry needs at least one
//! case that triggers it and one that does not (`tests::every_rule_has_cases`).
//! Add your rule's cases here.

use super::test_support::{Scenario, call, progress_with, write_call};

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

pub(super) const ASK: &str = "agboard message ask --actor ai --questions-json '{}'";

/// A Claude Code Skill call, as the transcript reader records it.
fn skill(name: &str) -> super::Call {
    super::Call {
        name: "Skill".into(),
        command: name.into(),
        path: String::new(),
    }
}
const PR: &str = "gh pr create --title x --body y";

fn running(message: &'static str, calls: Vec<super::Call>) -> Scenario {
    Scenario::turn(message, calls, Some(progress_with(true, &[])))
}

pub fn all() -> Vec<Case> {
    let mut cases = Vec::new();
    // question
    cases.extend([
        case(
            "question",
            "a question never put on the board",
            true,
            Scenario::turn("May I proceed?", vec![call("ls")], None),
        ),
        case(
            "question",
            "a question asked with message ask",
            false,
            Scenario::turn("May I proceed?", vec![call(ASK)], None),
        ),
        case(
            "question",
            "an orchestrator chat asks its own question in the chat",
            false,
            Scenario::turn("May I proceed?", vec![call("ls")], None).in_orchestrator_session(),
        ),
        case(
            "question",
            "a chat confirms a report after the return Skill",
            false,
            Scenario::turn(
                "Which card, #42 or #43?",
                vec![skill("agboard:return")],
                None,
            ),
        ),
        case(
            "question",
            "a Codex chat confirms a report after reading the return topic",
            false,
            Scenario::turn(
                "Which card, #42 or #43?",
                vec![call("agboard skills return")],
                None,
            ),
        ),
        case(
            "question",
            "a chat asks for a review after the current-spec Skill",
            false,
            Scenario::turn(
                "Shall I change anything in the draft?",
                vec![skill("agboard:current-spec")],
                None,
            ),
        ),
        case(
            "question",
            "a chat asks for a review after checking a current-spec draft",
            false,
            Scenario::turn(
                "Shall I change anything in the draft?",
                vec![call("agboard --project demo spec check draft.md")],
                None,
            ),
        ),
        case(
            "question",
            "a chat asks which changes to review after comparing a saved spec",
            false,
            Scenario::turn(
                "Shall I read the changed statements again?",
                vec![call("agboard --project demo spec diff --feature AUTH")],
                None,
            ),
        ),
        case(
            "question",
            "a card's session that checks a draft still asks on the board",
            true,
            Scenario::turn(
                "May I proceed?",
                vec![call("agboard spec check draft.md")],
                None,
            )
            .in_board_session(),
        ),
        case(
            "question",
            "another Skill does not make the question a report's",
            true,
            Scenario::turn("May I proceed?", vec![skill("agboard:remote")], None),
        ),
        case(
            "question",
            "a card's session with the return topic still asks on the board",
            true,
            Scenario::turn("May I proceed?", vec![call("agboard skills return")], None)
                .in_board_session(),
        ),
        case(
            "question",
            "a card's session still puts its question on the board",
            true,
            Scenario::turn("May I proceed?", vec![call("ls")], None).in_board_session(),
        ),
        case(
            "question",
            "a reply that is not a question",
            false,
            Scenario::turn("All done.", vec![], None),
        ),
        case(
            "question",
            "no readable transcript",
            false,
            Scenario {
                message: Some("May I proceed?"),
                ..Scenario::default()
            },
        ),
    ]);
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
    // result-pr
    cases.extend([
        case(
            "result-pr",
            "a pull request and no result",
            true,
            running("Done.", vec![call(PR)]),
        ),
        case(
            "result-pr",
            "a pull request with a recorded result",
            false,
            running(
                "Done.",
                vec![
                    call(PR),
                    call("agboard result add 5 --summary s --actor ai"),
                ],
            ),
        ),
        case(
            "result-pr",
            "a pull request while no AI task runs",
            false,
            Scenario::turn("Done.", vec![call(PR)], Some(progress_with(false, &[]))),
        ),
    ]);
    // result-artifact
    cases.extend([
        case(
            "result-artifact",
            "a push",
            true,
            running("Done.", vec![call("git push -u origin feature/x")]),
        ),
        case(
            "result-artifact",
            "a screenshot command",
            true,
            running("Done.", vec![call("screencapture -x /tmp/shot.png")]),
        ),
        case(
            "result-artifact",
            "an image written by a tool",
            true,
            running("Done.", vec![write_call("/tmp/mock.PNG")]),
        ),
        case(
            "result-artifact",
            "reading an image and a plain command",
            false,
            running("Done.", vec![call("ls /tmp/shot.png"), call("cargo test")]),
        ),
        case(
            "result-artifact",
            "a push next to a pull request (the pull request rule covers it)",
            false,
            running(
                "Done.",
                vec![call(PR), call("git push -u origin feature/x")],
            ),
        ),
    ]);
    cases.extend(super::record_cases::all());
    cases.extend(super::cases_question::all());
    cases.extend(super::cases_state::all());
    cases.extend(super::cases_lane::all());
    cases
}
