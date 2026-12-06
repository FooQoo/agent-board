//! A run-state report: the one function `agboard state` and the board's agent-status route call.

use chrono::{DateTime, Utc};

use crate::business::store::{FileStore, Reporter, RunReport};
use crate::domain::{ChangeContext, ProjectId, RunState};
use crate::error::CliError;

/// Report `state` for card `id`. Under the save lock the store first asks whether the board runs
/// the card (`is_board_managed`: the card's or its epic's newest run is open). Such a card is left
/// as it is and the report succeeds with `managed_by_board_run`; a database that cannot be read
/// is an error, so a report is never let through on a guess. The answer carries the card's run
/// state, as the board shows it.
pub fn report(
    files: &FileStore,
    project: &ProjectId,
    id: i64,
    state: RunState,
    ctx: ChangeContext,
    reporter: Reporter<'_>,
    now: DateTime<Utc>,
) -> Result<RunReport, CliError> {
    let shared = files.shared_dir();
    let board_runs = || super::is_board_managed(shared, project, id);
    let mut result = files.report_run_state(project, id, state, ctx, reporter, &board_runs, now)?;
    super::view::put_on_task(shared, project, &mut result.value);
    Ok(result)
}
