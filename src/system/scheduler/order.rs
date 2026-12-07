//! The order in which waiting runs start: the order of their cards on the board now.
//!
//! A run copies its card's place into `work_items.rank` when it is queued, and nothing updates
//! that copy. The card's place is read again when the start order is chosen, as the card's agent
//! is read when the run starts, so a person who reorders the cards while the runs wait reorders
//! their starts too.

use std::str::FromStr;

use rusqlite::Connection;

use super::SchedulerStore;
use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::system::runs::is_run_key;
use crate::system::store::{RuntimeError, WorkId};

/// The columns a start order query selects, in this order: the work id, its project, the card
/// the run was started from (if any), and the rank copied when it was queued.
pub(super) const ORDER_COLUMNS: &str =
    "w.id, w.project_id, (SELECT b.task_id FROM board_runs b WHERE b.work_id = w.id), w.rank";

struct Queued {
    work_id: WorkId,
    project: String,
    task_id: Option<i64>,
    rank: i64,
}

impl SchedulerStore {
    /// Runs `sql`, which selects [`ORDER_COLUMNS`], and returns the work ids in board order: the
    /// card's place now, then the work id. A run with no card of its own (a request's planning,
    /// an epic's run) and a card that cannot be read keep the rank copied when they were queued.
    pub(super) fn in_board_order(
        &self,
        connection: &Connection,
        sql: &str,
        params: impl rusqlite::Params,
    ) -> Result<Vec<WorkId>, RuntimeError> {
        let mut statement = connection.prepare(sql)?;
        let rows = statement.query_map(params, |row| {
            Ok(Queued {
                work_id: WorkId(row.get(0)?),
                project: row.get(1)?,
                task_id: row.get(2)?,
                rank: row.get(3)?,
            })
        })?;
        let mut queued = rows.collect::<Result<Vec<_>, _>>()?;
        if let Some(shared) = &self.shared {
            let files = FileStore::open(shared);
            for run in &mut queued {
                if let Some(position) = card_position(&files, &run.project, run.task_id) {
                    run.rank = position;
                }
            }
        }
        queued.sort_by_key(|run| (run.rank, run.work_id.0));
        Ok(queued.into_iter().map(|run| run.work_id).collect())
    }
}

/// The place of the card a run was started from, as the board holds it now.
fn card_position(files: &FileStore, project: &str, task_id: Option<i64>) -> Option<i64> {
    let task_id = task_id.filter(|id| !is_run_key(*id))?;
    let project = ProjectId::from_str(project).ok()?;
    files.card_position(&project, task_id).ok()
}
