//! Registering the run of a card in one transaction.

use crate::system::{store::NewWork, store::RuntimeError, store::RuntimeStore, store::WorkId};

/// What [`RuntimeStore::register_card_run`] records.
pub struct CardRunRecord<'a> {
    pub work: NewWork<'a>,
    /// The card's number, or the run key of an epic's run.
    pub task_id: i64,
    pub provider: crate::system::scheduler::Provider,
    /// The agent the run keeps; `None` for a card's run that starts as the card's agent.
    pub kept_agent: Option<&'a str>,
    /// The first message, authorized for direct execution.
    pub brief: &'a [u8],
    pub authorized_by: &'a str,
    pub now: i64,
    /// The provider and the id of the saved session the run resumes.
    pub resume: Option<(&'a str, &'a str)>,
}

impl RuntimeStore {
    /// Registers the run of a card (or of an epic, by its run key) in one transaction: the work
    /// item, its provider and kept agent, the authorized first message, the saved session it
    /// resumes, and the link to the card. A failure leaves none of them behind, so no work item
    /// is ever left without the card it runs.
    pub fn register_card_run(&self, run: &CardRunRecord<'_>) -> Result<WorkId, RuntimeError> {
        self.write(|tx| {
            let item = Self::create_work_in(tx, &run.work)?;
            crate::system::scheduler::configure_agent_work_in(
                tx,
                item.id,
                run.provider,
                false,
                run.kept_agent,
            )?;
            let contract = self.authorize_direct_execution_in(
                tx,
                item.id,
                run.brief,
                run.authorized_by,
                run.now,
            )?;
            if let Some((provider, native_id)) = run.resume {
                Self::seed_resume_session_in(tx, item.id, contract.id, provider, native_id)?;
            }
            Self::link_board_run_in(tx, item.id, run.work.project_id, run.task_id)?;
            Ok(item.id)
        })
    }
}
