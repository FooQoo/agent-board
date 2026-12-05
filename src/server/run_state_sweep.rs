//! The sweep that derives the run state of every card the board runs.
//!
//! It reads the scheduler's facts for all cards with one query, derives each card's state with
//! the card's own file data from the index, replaces the cache the Summary reads, and announces
//! the cards whose state changed with the `runState` facet. It runs after each round of the
//! scheduler's worker, and at least every two seconds.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use super::AppState;
use super::run_state_cache::ProjectStates;
use crate::domain::ProjectId;
use crate::file_store::FileStore;
use crate::file_store::projection::{ChangeSet, Facet, Resource, ResourceChange, ResourceId};
use crate::runtime::run_state::{card_facts, derive, read_epic_run_keys, read_facts, run_of_card};

/// The longest wait between two sweeps.
const INTERVAL: Duration = Duration::from_secs(2);

/// Keep the cache of run states current for as long as the server runs.
pub(super) fn spawn(state: &Arc<AppState>) {
    let state = state.clone();
    tokio::spawn(async move {
        loop {
            let sweeping = state.clone();
            let _ = tokio::task::spawn_blocking(move || refresh_run_states(&sweeping)).await;
            tokio::select! {
                () = state.runtime.swept() => {}
                () = tokio::time::sleep(INTERVAL) => {}
            }
        }
    });
}

/// Derive every card's state once and announce the ones that changed.
pub(super) fn refresh_run_states(state: &Arc<AppState>) {
    // The runs of finished cards give back their slot and workspace before states are derived.
    super::finished_runs::release_finished_runs(state);
    let files = FileStore::open(&state.shared);
    let limit = |project: &str, agent: &str| {
        let project = project.parse::<ProjectId>().ok()?;
        let agent = files.registered_agent(&project, agent).ok().flatten()?;
        Some(agent.max_sessions.get())
    };
    let card_agent = |project: &str, id: i64| {
        let project = project.parse::<ProjectId>().ok()?;
        files.agent_of_card(&project, id).ok().flatten()
    };
    let (facts, epics) = match state.runtime.store.read(|connection| {
        Ok((
            read_facts(connection, None, &limit, &card_agent)?,
            read_epic_run_keys(connection, None)?,
        ))
    }) {
        Ok(read) => read,
        Err(error) => {
            eprintln!("run states: reading the scheduler failed: {error}");
            return;
        }
    };
    let now = chrono::Utc::now().timestamp();
    let mut next: HashMap<String, ProjectStates> = HashMap::new();
    // The cards whose stop the recovery may undo (see `recovery`).
    let mut stopped: Vec<super::recovery::Stopped> = Vec::new();
    {
        let index = state.index.read().unwrap_or_else(|e| e.into_inner());
        for (project, entry) in index.entries() {
            let Some(view) = entry.last_good() else {
                continue;
            };
            for task in &view.tasks {
                let Some(run) = run_of_card(&facts, &epics, project.as_str(), task) else {
                    continue;
                };
                let info = derive(&card_facts(task), Some(run), now);
                if super::recovery::wants(task, &info) {
                    stopped.push(super::recovery::Stopped::card(
                        project.clone(),
                        task.clone(),
                        info.clone(),
                    ));
                }
                next.entry(project.to_string())
                    .or_default()
                    .cards
                    .insert(task.id, info);
            }
            // The runs of the epics are recovered like the runs of cards.
            super::recovery::collect_epics(state, project, view, &facts, now, &mut stopped);
        }
    }
    for (project, ids) in state.run_states.replace(next) {
        let Ok(project_id) = project.parse::<ProjectId>() else {
            continue;
        };
        state.changed.publish(ChangeSet {
            project_id,
            changes: ids
                .into_iter()
                .map(|id| ResourceChange {
                    resource: Resource::Task,
                    id: ResourceId::Task(id),
                    facets: vec![Facet::RunState],
                })
                .collect(),
        });
    }
    super::recovery::recover(state, &stopped);
}
