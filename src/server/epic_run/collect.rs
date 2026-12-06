//! Reading the facts of an epic's run: the branch of its worktree and the log of its earlier runs,
//! put together with the cards' own facts into the progress the instructions carry.

use std::path::Path;

use super::branch;
use super::facts::Facts;
use super::progress::{Fact, Progress, build};
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::server::api::run_log::handoff::{HandoffSource, conversation};
use crate::system::execution::hide_secrets;
use crate::system::{runs::RunOwner, runs::is_run_key};

/// The progress of the epic's run now. `new_session` says the run starts a session that does not
/// know the earlier runs: it then carries their log as well, and a resumed session, which holds
/// the log already, does not.
pub(crate) fn collect(
    state: &AppState,
    project: &ProjectId,
    facts: &Facts,
    key: i64,
    workspace: &Path,
    new_session: bool,
) -> Progress {
    debug_assert!(is_run_key(key));
    let owner = RunOwner::Epic(key);
    let ran_before = state
        .runtime
        .store
        .owner_runs(project.as_str(), &owner)
        .map(|runs| !runs.is_empty())
        .unwrap_or(false);
    let log_wanted = new_session && ran_before;
    let log = if log_wanted {
        let log_dir =
            crate::system::mode::data_dir_of(&state.shared).join(crate::id_name!("-logs"));
        let source = HandoffSource {
            store: &state.runtime.store,
            log_dir: &log_dir,
            project: project.as_str(),
            owner,
            workspace,
            history: &[],
        };
        match conversation(&source) {
            Some(text) => Fact::Known(hide_secrets(&text)),
            None => Fact::Unknown("no log of the earlier runs could be read".to_owned()),
        }
    } else {
        Fact::Unknown("the run does not carry it".to_owned())
    };
    let branch = branch::read(&state.runtime.store, project.as_str(), key);
    build(facts, branch, log, log_wanted)
}
