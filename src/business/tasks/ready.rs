//! What an AI card needs before it leaves the Backlog or starts: at least one acceptance
//! condition and one final result plan. A missing final plan is filled with a default; a missing
//! condition is refused, because only a person or a planning agent can say what finished means.

use std::path::Path;

use crate::business::store::FileStore;
use crate::business::store::frontmatter;
use crate::business::store::history_language::HistoryLanguage;
use crate::business::store::model::TaskFile;
use crate::business::store::reader;
use crate::domain::{Assignee, ProjectId};
use crate::error::CliError;

/// The TASK.md text of an AI card that is ready to work: `None` when it already is, the text with
/// the default final result plan added when only that is missing, and `AcceptanceRequired` when
/// there is no acceptance condition. A frontmatter that cannot be read is left to the checks that
/// report it.
pub(in crate::business) fn ready_text(
    id: i64,
    text: &str,
    language: HistoryLanguage,
) -> Result<Option<String>, CliError> {
    if frontmatter::parse(text).acceptance.is_empty() {
        return Err(CliError::AcceptanceRequired { id });
    }
    let (mut plans, defects) = frontmatter::result_plans_of(text, true);
    if !defects.is_empty() || plans.iter().any(|plan| plan.is_final) {
        return Ok(None);
    }
    plans.push(frontmatter::ResultPlan {
        id: String::new(),
        content: language
            .text(
                "A report of what was made (1 to 3 lines)",
                "何ができたかの報告(1〜3 行)",
            )
            .to_owned(),
        condition: language
            .text("When the work is done", "作業が終わったとき")
            .to_owned(),
        is_final: true,
    });
    frontmatter::compose_result_plans(text, &plans)
        .map(Some)
        .map_err(|defect| CliError::FileInvalid {
            file: format!("tasks/{id}/TASK.md"),
            field: defect.field,
            reason: defect.reason,
        })
}

impl FileStore {
    /// Check that a stored card may go to Todo or Doing. A card a person owns needs nothing.
    /// Returns the TASK.md text to save when the default final plan was added, or `None`.
    pub(in crate::business) fn ensure_ready_to_work(
        &self,
        shared: &Path,
        project: &ProjectId,
        task: &TaskFile,
        language: HistoryLanguage,
    ) -> Result<Option<String>, CliError> {
        if task.assignee != Assignee::Ai {
            return Ok(None);
        }
        let text = reader::read_body(shared, project, task.id)?;
        ready_text(task.id, &text, language)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCEPTANCE: &str = "acceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n";

    fn plans_of(text: &str) -> Vec<frontmatter::ResultPlan> {
        let (plans, defects) = frontmatter::result_plans_of(text, true);
        assert!(defects.is_empty(), "{defects:?}");
        plans
    }

    #[test]
    fn a_text_with_no_acceptance_is_refused() {
        for text in [
            "Work.\n",
            "---\nacceptance: []\n---\n\nWork.\n",
            "---\nresultPlans:\n  - id: RP-1\n    content: A report\n    condition: When done\n    final: true\n---\n\nWork.\n",
        ] {
            let error = ready_text(7, text, HistoryLanguage::English).unwrap_err();
            assert!(
                matches!(error, CliError::AcceptanceRequired { id: 7 }),
                "{error:?}"
            );
        }
    }

    #[test]
    fn a_text_with_a_final_plan_is_left_unchanged() {
        let text = format!(
            "---\n{ACCEPTANCE}resultPlans:\n  - id: RP-1\n    content: A report\n    condition: When done\n    final: true\n---\n\nWork.\n"
        );
        assert_eq!(
            ready_text(1, &text, HistoryLanguage::English).unwrap(),
            None
        );
    }

    #[test]
    fn a_missing_final_plan_is_added_in_english() {
        let text = format!("---\n{ACCEPTANCE}---\n\nWork.\n");
        let next = ready_text(1, &text, HistoryLanguage::English)
            .unwrap()
            .expect("the default plan is added");
        let plans = plans_of(&next);
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].id, "RP-1");
        assert_eq!(plans[0].content, "A report of what was made (1 to 3 lines)");
        assert_eq!(plans[0].condition, "When the work is done");
        assert!(plans[0].is_final);
        assert!(next.contains("It works."));
        assert!(next.contains("Work."));
    }

    #[test]
    fn a_missing_final_plan_is_added_in_japanese() {
        let text = format!("---\n{ACCEPTANCE}---\n\n本文。\n");
        let next = ready_text(1, &text, HistoryLanguage::Japanese)
            .unwrap()
            .expect("the default plan is added");
        let plans = plans_of(&next);
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].id, "RP-1");
        assert_eq!(plans[0].content, "何ができたかの報告(1〜3 行)");
        assert_eq!(plans[0].condition, "作業が終わったとき");
        assert!(plans[0].is_final);
    }

    #[test]
    fn the_default_plan_takes_the_next_free_number() {
        let text = format!(
            "---\n{ACCEPTANCE}resultPlans:\n  - id: RP-1\n    content: Notes\n    condition: When drafted\n    final: false\n---\n\nWork.\n"
        );
        let next = ready_text(1, &text, HistoryLanguage::English)
            .unwrap()
            .expect("the default plan is added");
        let plans = plans_of(&next);
        assert_eq!(plans.len(), 2);
        assert_eq!(plans[0].id, "RP-1");
        assert!(!plans[0].is_final);
        assert_eq!(plans[1].id, "RP-2");
        assert!(plans[1].is_final);
    }
}
