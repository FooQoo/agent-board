//! What the board knows about a run besides its process: the request it plans for, and whether
//! a person asked to stop it.

use super::CliProviderAdapter;
use crate::business::store::FileStore;
use crate::system::runs::turn_context::BoardTurn;
use crate::system::scheduler::Claim;
use crate::system::{runs::BoardRunLink, runs::is_run_key, store::SessionPhase};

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

    /// The first message of a request's planning run: its brief, and, for a session that starts
    /// new, the project's progress table after it. The planning session runs without the board's
    /// hooks and is not given the table with each message, so this is the one time it gets it;
    /// a saved session resumed with the answers already read it.
    pub(super) fn request_plan_prompt(&self, claim: &Claim) -> Option<String> {
        let brief = self.request_plan_brief(claim)?;
        if claim.native_id.is_some() {
            return Some(brief);
        }
        match self.request_plan_table(claim) {
            Some(table) if !table.is_empty() => Some(format!(
                "{}\n\n## The progress table\n\n{table}\n",
                brief.trim_end()
            )),
            _ => Some(brief),
        }
    }

    /// The framed progress table of the project a request's planning run plans for.
    fn request_plan_table(&self, claim: &Claim) -> Option<String> {
        let shared = self.data_dir.clone()?;
        let Ok(Some(BoardRunLink::Request { project_id, .. })) =
            self.store.as_ref()?.board_run_link_of(claim.work_id)
        else {
            return None;
        };
        let project = FileStore::open(&shared)
            .projects()
            .ok()?
            .into_iter()
            .find(|meta| meta.id.as_str() == project_id)?;
        Some(crate::system::runs::board_context::progress_for(
            &shared,
            &project.name,
        ))
    }

    /// The board an external provider's session works on, whose progress table and `agboard` usage
    /// the client adds to each message: the provider has no hook of its own. `None` for any
    /// other provider, for a request's planning run, and for a work item that was not started
    /// from the board.
    pub(super) fn board_turn(&self, claim: &Claim) -> Option<BoardTurn> {
        claim.provider.external()?;
        let shared = self.data_dir.clone()?;
        let (project_id, task_id) = match self.store.as_ref()?.board_run_link_of(claim.work_id) {
            Ok(Some(BoardRunLink::Task {
                project_id,
                task_id,
            })) => (project_id, Some(task_id).filter(|id| !is_run_key(*id))),
            // A request's planning run gets the table once, in its first message (see
            // `request_plan_prompt`), as a hooked provider's planning session does.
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
