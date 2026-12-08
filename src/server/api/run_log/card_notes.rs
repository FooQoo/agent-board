//! The notes of a card, whose planning runs the card's whole log shows with its own runs.

use crate::domain::ProjectId;
use crate::error::CliError;
use crate::server::AppState;
use crate::server::store::with_files;

/// The IDs of the notes of card `task_id`, after checking that the card exists.
pub(super) async fn of(
    state: &AppState,
    project: ProjectId,
    task_id: i64,
) -> Result<Vec<String>, CliError> {
    with_files(state, move |store| {
        store.task(&project, task_id)?;
        Ok(store
            .card_notes(&project, task_id)
            .unwrap_or_default()
            .into_iter()
            .map(|note| note.id)
            .collect())
    })
    .await
}
