//! The run states of the cards, as the last sweep derived them.
//!
//! The Summary, a card's detail, and the resume note read the cache, so they show the same state
//! and listing the cards costs no query however many there are. The sweep (`run_state_sweep`)
//! replaces it every two seconds and announces what changed. It holds the result of
//! `run_state::derive_cards`, the derivation every reader uses.

use std::collections::HashMap;
use std::sync::RwLock;

use sha2::{Digest, Sha256};

use crate::business::store::FileStore;
use crate::business::store::reader::ProjectSnapshot;
use crate::domain::RunStateInfo;

/// The derived states of one project's cards that have a run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ProjectStates {
    pub cards: HashMap<i64, RunStateInfo>,
}

impl ProjectStates {
    /// The Summary version with the states mixed in, so the `ETag` moves when a state does.
    /// A project without derived states keeps the projection's own version.
    pub(crate) fn mixed_version(&self, version: &str) -> String {
        if self.cards.is_empty() {
            return version.to_owned();
        }
        let mut cards: Vec<_> = self.cards.iter().collect();
        cards.sort_by_key(|(id, _)| **id);
        let bytes = serde_json::to_vec(&cards).unwrap_or_default();
        let digest = Sha256::digest(bytes);
        let suffix: String = digest.iter().take(6).map(|b| format!("{b:02x}")).collect();
        format!("{version}.{suffix}")
    }
}

/// Every project's states.
#[derive(Debug, Default)]
pub(crate) struct RunStateCache {
    projects: RwLock<HashMap<String, ProjectStates>>,
}

impl RunStateCache {
    /// The states of one project; none before the first sweep.
    pub(crate) fn project(&self, project: &str) -> ProjectStates {
        self.projects
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(project)
            .cloned()
            .unwrap_or_default()
    }

    /// A project read from the index with the states of the last sweep put on its cards, by the
    /// same rule as the Summary (`run_state::apply_states`): a card's detail and the board show the
    /// same state.
    pub(crate) fn board_of(&self, files: &FileStore, read: &ProjectSnapshot) -> ProjectSnapshot {
        let mut snapshot = files.board_of(read);
        let states = self.project(snapshot.project.id.as_str());
        crate::system::runs::state::apply_states(&mut snapshot.tasks, &states.cards);
        snapshot
    }

    /// Replace everything; the cards whose state is new, changed, or gone, by project.
    pub(crate) fn replace(&self, next: HashMap<String, ProjectStates>) -> Vec<(String, Vec<i64>)> {
        let mut projects = self.projects.write().unwrap_or_else(|e| e.into_inner());
        let mut changed = Vec::new();
        for name in projects
            .keys()
            .chain(next.keys())
            .collect::<std::collections::BTreeSet<_>>()
        {
            let before = projects.get(name).map(|p| &p.cards);
            let after = next.get(name).map(|p| &p.cards);
            let empty = HashMap::new();
            let (before, after) = (before.unwrap_or(&empty), after.unwrap_or(&empty));
            let mut ids: Vec<i64> = before
                .keys()
                .chain(after.keys())
                .copied()
                .filter(|id| before.get(id) != after.get(id))
                .collect();
            ids.sort_unstable();
            ids.dedup();
            if !ids.is_empty() {
                changed.push((name.clone(), ids));
            }
        }
        *projects = next;
        changed
    }
}
