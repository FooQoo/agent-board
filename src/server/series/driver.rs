//! Driving a series: one look at the epic, then the starts or the stop it calls for. Every step
//! holds one lock and judges stored state plus run states, so a restart, a second tick, or a
//! second press of the control cannot start a card twice.

use std::collections::HashSet;
use std::sync::Mutex;

use super::decide::{Run, decide};
use super::facts::gather;
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::validate::EpicId;
use crate::rap::{EpicSeries, SeriesStop};
use crate::server::AppState;
use crate::server::api::board_run_start::{Order, Refusal, StartError, start_card_run};

/// Serializes every change of a series: the control, the stop, and the driver's steps.
pub(super) static SERIES_LOCK: Mutex<()> = Mutex::new(());

pub(super) fn now_secs() -> i64 {
    crate::clock::now().timestamp()
}

fn rap_failure(error: crate::rap::RapError) -> CliError {
    CliError::DatabaseError {
        reason: error.to_string(),
    }
}

fn stopped_with(series: &mut EpicSeries, stop: SeriesStop) {
    series.running = false;
    series.stop = Some(stop);
    series.updated_at = now_secs();
}

/// One step of a running series. The caller holds `SERIES_LOCK`.
pub(super) fn step(
    state: &AppState,
    project: &ProjectId,
    epic: &EpicId,
    series: &mut EpicSeries,
) -> Result<(), CliError> {
    if !series.running {
        return Ok(());
    }
    let files = FileStore::open(&state.shared);
    let facts = match gather(&files, &state.rap.store, project, epic) {
        Ok(facts) => facts,
        Err(CliError::EpicNotFound { .. }) => {
            let stop = SeriesStop {
                kind: "error".to_owned(),
                task_id: None,
                message: "The epic no longer exists.".to_owned(),
            };
            stopped_with(series, stop);
            return state
                .rap
                .store
                .save_epic_series(series)
                .map_err(rap_failure);
        }
        Err(error) => return Err(error),
    };
    let started: HashSet<i64> = series.started.iter().copied().collect();
    let decision = decide(&facts.waves, &facts.cards, &started);
    if let Some(stop) = decision.stop {
        // A failed run the scheduler would retry is given up, so the failure is final and
        // nothing starts behind the person's back.
        if let Some(card) = stop.task_id.and_then(|id| facts.cards.get(&id))
            && stop.kind == "failed"
            && matches!(card.run, Run::Retrying { .. })
            && let Some(work) = card.work_id
        {
            state
                .rap
                .store
                .cancel_failed_board_run(work)
                .map_err(rap_failure)?;
        }
        stopped_with(series, stop);
        state
            .rap
            .store
            .save_epic_series(series)
            .map_err(rap_failure)?;
        state.rap.notify("epic_series", None, None);
        return Ok(());
    }
    for id in decision.start {
        // The card is recorded before it is queued: a crash between the two leaves a card the
        // series will not start again, never one it starts twice.
        series.started.push(id);
        series.updated_at = now_secs();
        state
            .rap
            .store
            .save_epic_series(series)
            .map_err(rap_failure)?;
        match start_card_run(state, project, id, false, Order::Ignore) {
            Ok(_) => state.rap.notify("epic_series", None, None),
            Err(StartError::Refused {
                kind: Refusal::Busy,
                ..
            }) => {
                series.started.pop();
                state
                    .rap
                    .store
                    .save_epic_series(series)
                    .map_err(rap_failure)?;
                break;
            }
            Err(error) => {
                series.started.pop();
                let (kind, message) = match error {
                    StartError::Refused { kind, reason } => (
                        if kind == Refusal::NoTool {
                            "no_tool"
                        } else {
                            "paused"
                        },
                        format!("Card {id} did not start: {reason}"),
                    ),
                    StartError::Cli(error) => ("error", error.to_string()),
                    StartError::Rap(error) => ("error", error.to_string()),
                };
                let stop = SeriesStop {
                    kind: kind.to_owned(),
                    task_id: Some(id),
                    message,
                };
                stopped_with(series, stop);
                state
                    .rap
                    .store
                    .save_epic_series(series)
                    .map_err(rap_failure)?;
                state.rap.notify("epic_series", None, None);
                break;
            }
        }
    }
    Ok(())
}

/// One pass over every running series; a failing series does not hold up the others.
pub(super) fn tick(state: &AppState) {
    let _guard = SERIES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(running) = state.rap.store.running_series() else {
        return;
    };
    for (raw_project, raw_epic) in running {
        let (Ok(project), Ok(epic)) =
            (raw_project.parse::<ProjectId>(), raw_epic.parse::<EpicId>())
        else {
            continue;
        };
        let Ok(Some(mut series)) = state.rap.store.epic_series(&raw_project, &raw_epic) else {
            continue;
        };
        if let Err(error) = step(state, &project, &epic, &mut series) {
            eprintln!(
                "Series of epic {raw_epic} in project {raw_project} did not advance: {error}"
            );
        }
    }
}
