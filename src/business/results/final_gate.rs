//! The final-result gate: an AI card with unmet acceptance conditions does not take a final
//! result. The result is refused with `acceptance_unmet` and nothing is recorded; the agent meets
//! the conditions, or settles them with the person, and records the final result again.
//!
//! Only an AI card in Todo or Doing is gated. A Done card taking its first late final result,
//! a publication record, and a progress result are not.

use std::path::Path;

use crate::business::store::frontmatter::AcceptanceItem;
use crate::business::store::history::{ParseMode, parse_task};
use crate::business::store::io;
use crate::business::store::layout;
use crate::business::store::model::TaskFile;
use crate::domain::{Assignee, Column};
use crate::error::CliError;

/// The acceptance conditions of the card that are not met, from its TASK.md. A TASK.md whose
/// conditions cannot be read has none to list.
pub(super) fn unmet_conditions(
    shared: &Path,
    project_dir: &Path,
    id: i64,
) -> Result<Vec<AcceptanceItem>, CliError> {
    let md_path = layout::task_md(&layout::task_dir(project_dir, id));
    let label = layout::shared_label(shared, &md_path);
    let parsed = parse_task(&io::read_text(&md_path, &label)?, ParseMode::Stored);
    if !parsed.acceptance_defects.is_empty() {
        return Ok(Vec::new());
    }
    Ok(parsed.acceptance.into_iter().filter(|i| !i.done).collect())
}

/// Refuse the final result of an AI card in Todo or Doing that has unmet conditions.
pub(super) fn refuse_if_unmet(
    shared: &Path,
    project_dir: &Path,
    task: &TaskFile,
) -> Result<(), CliError> {
    if task.assignee != Assignee::Ai || !matches!(task.task_status, Column::Todo | Column::Doing) {
        return Ok(());
    }
    let unmet: Vec<String> = unmet_conditions(shared, project_dir, task.id)?
        .into_iter()
        .map(|item| item.id)
        .collect();
    if unmet.is_empty() {
        return Ok(());
    }
    Err(CliError::AcceptanceUnmet { id: task.id, unmet })
}
