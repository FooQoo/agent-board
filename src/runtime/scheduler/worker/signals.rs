//! What the board knows about a run besides its process: the request it plans for, and whether
//! a person asked to stop it.

use super::CliProviderAdapter;
use crate::file_store::FileStore;
use crate::runtime::scheduler::Claim;
use crate::runtime::turn_context::BoardTurn;
use crate::runtime::{BoardRunLink, SessionPhase, is_run_key};

impl CliProviderAdapter {
    /// The language of the lines the board writes to a run's log: the board's saved language,
    /// read at each launch, and English for an adapter with no data area.
    pub(super) fn log_lang(&self) -> crate::foundation::lang::Lang {
        self.data_dir
            .as_deref()
            .map(crate::foundation::lang::saved_lang)
            .unwrap_or_default()
    }

    /// The first instruction of the work item's planning run when it is the planning run of a
    /// request, which registers its plan on the board and has no plan to approve.
    pub(super) fn request_plan_brief(&self, claim: &Claim) -> Option<String> {
        if claim.phase != SessionPhase::Planning {
            return None;
        }
        self.store
            .as_ref()?
            .request_plan_brief(claim.work_id)
            .ok()
            .flatten()
    }

    /// The board an external provider's session works on, whose progress table and `agboard` usage
    /// the client adds to each message: the provider has no hook of its own. `None` for any
    /// other provider, and for a work item that was not started from the board.
    pub(super) fn board_turn(&self, claim: &Claim) -> Option<BoardTurn> {
        claim.provider.external()?;
        let shared = self.data_dir.clone()?;
        let (project_id, task_id) = match self.store.as_ref()?.board_run_link_of(claim.work_id) {
            Ok(Some(BoardRunLink::Task {
                project_id,
                task_id,
            })) => (project_id, Some(task_id).filter(|id| !is_run_key(*id))),
            Ok(Some(BoardRunLink::Request { project_id, .. })) => (project_id, None),
            _ => return None,
        };
        let project = FileStore::open(&shared)
            .projects()
            .ok()?
            .into_iter()
            .find(|meta| meta.id.as_str() == project_id)?;
        Some(BoardTurn {
            shared,
            project: project.name,
            task_id,
        })
    }

    /// Whether a person asked to stop this run: its end is then final, never a retry.
    pub(super) fn stop_requested(&self, claim: &Claim) -> bool {
        self.store.as_ref().is_some_and(|store| {
            store
                .board_run_stop_requested(claim.work_id)
                .unwrap_or(false)
        })
    }
}

/// The time now, in seconds since the epoch.
pub(in crate::runtime::scheduler) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}
