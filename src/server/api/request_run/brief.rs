//! The first instruction of the run that continues the planning of a request.

use crate::domain::ProjectId;
use crate::server::AppState;
use crate::system::{runs::RunOwner, runs::SavedSession};

/// What the earlier runs of the plan did, for a session that cannot continue theirs.
pub(super) fn earlier_work(
    state: &AppState,
    project: &ProjectId,
    owner: &RunOwner,
    workspace: &std::path::Path,
) -> Option<String> {
    let log_dir = crate::system::mode::data_dir_of(&state.shared).join(crate::id_name!("-logs"));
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
    note: Option<super::resume::Note<'_>>,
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
    match note {
        Some(super::resume::Note::Person(text)) if !text.trim().is_empty() => {
            brief.push_str(&format!("## A note from the person\n\n{}\n\n", text.trim()));
        }
        Some(super::resume::Note::Answers(text)) if !text.trim().is_empty() => {
            brief.push_str(&format!(
                "## The answers to your questions\n\nThe person answered questions you asked for this plan. Continue the plan with them.\n\n{}\n\n",
                text.trim()
            ));
        }
        _ => {}
    }
    brief.push_str(base);
    brief
}
