//! The stored state of an epic's series (see `epic_series.sql`).

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use super::{RapError, RapStore};

/// Why a series stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesStop {
    /// `question`, `paused`, `failed`, `no_tool`, `nothing_left`, `person`, or `error`.
    pub kind: String,
    /// The card the reason is about, when it is about one.
    pub task_id: Option<i64>,
    pub message: String,
}

/// The stored series of one epic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpicSeries {
    pub project_id: String,
    pub epic_id: String,
    pub running: bool,
    /// The cards the series has started, in the order it started them.
    pub started: Vec<i64>,
    pub stop: Option<SeriesStop>,
    pub updated_at: i64,
}

impl RapStore {
    /// The series of an epic; `None` when it was never started.
    pub fn epic_series(&self, project: &str, epic: &str) -> Result<Option<EpicSeries>, RapError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT state, started_cards, stop_kind, stop_task_id, stop_message, updated_at
                     FROM epic_series WHERE project_id = ?1 AND epic_id = ?2",
                    params![project, epic],
                    |row| {
                        let state: String = row.get(0)?;
                        let started: String = row.get(1)?;
                        let kind: Option<String> = row.get(2)?;
                        Ok(EpicSeries {
                            project_id: project.to_owned(),
                            epic_id: epic.to_owned(),
                            running: state == "running",
                            started: started.split(',').filter_map(|s| s.parse().ok()).collect(),
                            stop: kind.map(|kind| SeriesStop {
                                kind,
                                task_id: row.get(3).ok().flatten(),
                                message: row.get(4).ok().flatten().unwrap_or_default(),
                            }),
                            updated_at: row.get(5)?,
                        })
                    },
                )
                .optional()?)
        })
    }

    /// Every series that is running, as `(project, epic)`.
    pub fn running_series(&self) -> Result<Vec<(String, String)>, RapError> {
        self.read(|conn| {
            let mut statement = conn.prepare(
                "SELECT project_id, epic_id FROM epic_series WHERE state = 'running'
                 ORDER BY updated_at, project_id, epic_id",
            )?;
            let rows = statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    /// Saves a series, replacing the stored one.
    pub fn save_epic_series(&self, series: &EpicSeries) -> Result<(), RapError> {
        let started = series
            .started
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let (kind, task, message) = match &series.stop {
            Some(stop) => (Some(&stop.kind), stop.task_id, Some(&stop.message)),
            None => (None, None, None),
        };
        self.write(|tx| {
            tx.execute(
                "INSERT INTO epic_series
                   (project_id, epic_id, state, started_cards, stop_kind, stop_task_id,
                    stop_message, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT (project_id, epic_id) DO UPDATE SET
                   state = ?3, started_cards = ?4, stop_kind = ?5, stop_task_id = ?6,
                   stop_message = ?7, updated_at = ?8",
                params![
                    series.project_id,
                    series.epic_id,
                    if series.running { "running" } else { "stopped" },
                    started,
                    kind,
                    task,
                    message,
                    series.updated_at
                ],
            )?;
            Ok(())
        })
    }

    /// Why a queued work item waits (`retry_wait`, `retry_exhausted`, `rate_limited`, ...).
    pub fn work_waiting_reason(&self, work_id: i64) -> Result<Option<String>, RapError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT waiting_reason FROM scheduler_work WHERE work_id = ?1",
                    [work_id],
                    |row| row.get(0),
                )
                .optional()?
                .flatten())
        })
    }

    /// Gives up a run that failed and waits to be retried: the work item is canceled and its
    /// workspace reservation released, so the failure is final and the card can be started
    /// again. A work item that is done or already canceled is left as it is.
    pub fn cancel_failed_board_run(&self, work_id: i64) -> Result<(), RapError> {
        self.write(|tx| {
            tx.execute(
                "UPDATE work_items SET lane = 'canceled', phase = 'canceled',
                     version = version + 1
                 WHERE id = ?1 AND lane NOT IN ('done', 'canceled')",
                [work_id],
            )?;
            tx.execute(
                "DELETE FROM scheduler_workspaces WHERE work_id = ?1",
                [work_id],
            )?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_series_is_saved_replaced_and_listed_while_running() {
        let dir = tempfile::tempdir().unwrap();
        let store = RapStore::open(&dir.path().join("rap.db")).unwrap();
        assert_eq!(store.epic_series("p", "E").unwrap(), None);
        let mut series = EpicSeries {
            project_id: "p".into(),
            epic_id: "E".into(),
            running: true,
            started: vec![3, 5],
            stop: None,
            updated_at: 10,
        };
        store.save_epic_series(&series).unwrap();
        assert_eq!(store.epic_series("p", "E").unwrap(), Some(series.clone()));
        assert_eq!(
            store.running_series().unwrap(),
            vec![("p".to_owned(), "E".to_owned())]
        );
        series.running = false;
        series.stop = Some(SeriesStop {
            kind: "failed".into(),
            task_id: Some(5),
            message: "The run of card 5 failed.".into(),
        });
        store.save_epic_series(&series).unwrap();
        assert_eq!(store.epic_series("p", "E").unwrap(), Some(series));
        assert!(store.running_series().unwrap().is_empty());
    }
}
