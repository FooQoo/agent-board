//! The registry. Add a rule by adding an entry to [`RULES`] and a function it
//! points to, then its cases in `cases.rs` and a row in the rule list of
//! `docs/dev/concepts/agents.md` (and its Japanese copy).

use super::state_rules;
use super::{Area, Facts, Finding, Kind, Lang, Rule};

/// Every rule, in the order their reminders are listed.
pub const RULES: &[Rule] = &[
    entry("final-result", Area::Record, Kind::Definite, final_result),
    entry(
        "answer",
        Area::Question,
        Kind::Definite,
        state_rules::answer,
    ),
    entry(
        "request",
        Area::Question,
        Kind::Definite,
        state_rules::request,
    ),
    entry(
        "conditions",
        Area::Acceptance,
        Kind::Check,
        state_rules::conditions,
    ),
    entry(
        "epic-close",
        Area::Epic,
        Kind::Definite,
        state_rules::epic_close,
    ),
    entry(
        "stale-running",
        Area::RunState,
        Kind::Check,
        state_rules::stale_running,
    ),
    entry(
        "lane-review",
        Area::RunState,
        Kind::Check,
        state_rules::lane_review,
    ),
    entry(
        "next-task",
        Area::RunState,
        Kind::Check,
        state_rules::next_task,
    ),
];

/// A rule shown in the progress table.
const fn entry(
    id: &'static str,
    area: Area,
    kind: Kind,
    check: fn(&Facts) -> Vec<Finding>,
) -> Rule {
    Rule {
        id,
        area,
        kind,
        check,
    }
}

/// An AI task has all its conditions met and no final result: the final result is what completes it.
fn final_result(facts: &Facts) -> Vec<Finding> {
    let Some(progress) = facts.progress else {
        return Vec::new();
    };
    progress
        .final_result_missing
        .iter()
        .map(|task| {
            Finding::new(match facts.lang {
                Lang::En => format!(
                    "Task #{id} has all conditions met but no final result: record `agboard result add {id} --final ...`. The card completes when the final result is recorded and every planned result is delivered.",
                    id = task.id
                ),
                Lang::Ja => format!(
                    "タスク #{id} は受け入れ条件がすべて満たされていますが、最終成果が記録されていません。`agboard result add {id} --final ...` で記録してください。最終成果を記録し、予約した成果がすべて届くと、カードは完了します。",
                    id = task.id
                ),
            })
            .task(task.id)
        })
        .collect()
}
