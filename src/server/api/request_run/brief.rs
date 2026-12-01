//! The first instruction of the run that continues the planning of a request.

use crate::domain::ProjectId;
use crate::runtime::{RunOwner, SavedSession};
use crate::server::AppState;

/// What the earlier runs of the plan did, for a session that cannot continue theirs.
pub(super) fn earlier_work(
    state: &AppState,
    project: &ProjectId,
    owner: &RunOwner,
    workspace: &std::path::Path,
) -> Option<String> {
    let log_dir = crate::mode::data_dir_of(&state.shared).join(crate::id_name!("-logs"));
    crate::server::api::run_log::handoff::handoff(
        &crate::server::api::run_log::handoff::HandoffSource {
            store: &state.runtime.store,
            log_dir: &log_dir,
            project: project.as_str(),
            owner: owner.clone(),
            workspace,
            history: &[],
        },
    )
}

/// The first instruction of the run that continues a plan: what to check before registering
/// anything, the earlier runs' work when the session is new, the person's note, and the brief of
/// the plan itself.
#[allow(clippy::too_many_arguments)]
pub(super) fn continue_brief(
    state: &AppState,
    project: &ProjectId,
    owner: &RunOwner,
    workspace: &std::path::Path,
    saved: &Option<SavedSession>,
    request_id: &str,
    name: &str,
    note: Option<&str>,
    base: &str,
) -> String {
    let check = format!(
        "Check what is on the board already (`agboard --project \"{name}\" epic ls` and `agboard --project \"{name}\" ls`) before you register anything, and never register an epic or a card twice."
    );
    let mut brief = match saved {
        Some(_) => format!(
            "You are resuming the planning of request {request_id} from where you left off. {check}\n\n"
        ),
        None => {
            let earlier = earlier_work(state, project, owner, workspace);
            let mut text = format!(
                "A new session continues the planning of request {request_id}: the earlier session cannot be resumed. {check}\n\n"
            );
            if let Some(earlier) = earlier {
                text.push_str(earlier.trim_end());
                text.push_str("\n\n");
            }
            text
        }
    };
    if let Some(note) = note.map(str::trim).filter(|note| !note.is_empty()) {
        brief.push_str(&format!("## A note from the person\n\n{note}\n\n"));
    }
    brief.push_str(base);
    brief
}
