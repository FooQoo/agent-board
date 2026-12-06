//! The sweep that derives the run state of every card the board runs.
//!
//! It reads the scheduler's facts for all cards with one query, derives each card's state with
//! the card's own file data from the index (`run_state::derive_cards`, the derivation every reader
//! uses), replaces the cache the Summary and a card's detail read, and announces
//! the cards whose state changed with the `runState` facet. It runs after each round of the
//! scheduler's worker, and at least every two seconds.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use super::AppState;
use super::run_state_cache::ProjectStates;
use crate::business::store::FileStore;
use crate::business::store::projection::{ChangeSet, Facet, Resource, ResourceChange, ResourceId};
use crate::domain::ProjectId;
use crate::system::runs::state::{derive_cards, read_epic_run_keys, read_facts};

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
    let (facts, epics) = match state.runtime.store.read(|connection| {
        Ok((
            read_facts(connection, None, Some(&files))?,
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
            let cards = derive_cards(&facts, &epics, project.as_str(), &view.tasks, now);
            for task in &view.tasks {
                if let Some(info) = cards.get(&task.id)
                    && super::recovery::wants(state, project, task, info)
                {
                    stopped.push(super::recovery::Stopped::card(
                        project.clone(),
                        task.clone(),
                        info.clone(),
                    ));
                }
            }
            if !cards.is_empty() {
                next.entry(project.to_string()).or_default().cards = cards;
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
