//! Putting the derived run state on the views a caller reads.

use std::collections::HashMap;
use std::path::Path;

use chrono::Utc;

use super::facts::{
    CardKey, EpicKey, database_error, open_read_only, open_read_only_checked, read_epic_run_keys,
    read_facts, run_of_card,
};
use crate::business::store::FileStore;
use crate::business::store::model::TaskView;
use crate::domain::{
    CardFacts, Policy, ProjectId, RunFacts, RunReason, RunStateInfo, derive_run_state,
};
use crate::error::CliError;

/// How long a running card may record nothing before it counts as stalled.
const DEFAULT_STALL_MINUTES: i64 = 30;
/// The environment variable that sets the stall time, in minutes.
pub const STALL_MINUTES_VAR: &str = crate::env_name!("STALL_MINUTES");

/// The stall time in seconds: `AGBOARD_STALL_MINUTES`, or 30 minutes.
pub fn stall_secs() -> i64 {
    std::env::var(STALL_MINUTES_VAR)
        .ok()
        .and_then(|value| value.trim().parse::<i64>().ok())
        .filter(|minutes| *minutes > 0)
        .unwrap_or(DEFAULT_STALL_MINUTES)
        .saturating_mul(60)
}

/// What a card file says, for the rule. `last_activity` is the newest history entry or edit.
pub fn card_facts(task: &TaskView) -> CardFacts {
    let newest = task
        .history
        .iter()
        .map(|entry| entry.at)
        .fold(task.updated_at, |a, b| a.max(b));
    CardFacts {
        assignee: task.assignee,
        column: task.task_status,
        draft: task.draft.is_some(),
        archived: task.archived_at.is_some(),
        awaiting_answer: task.awaiting_answer,
        acceptance_done: task.acceptance.iter().filter(|item| item.done).count() as u32,
        acceptance_total: task.acceptance.len() as u32,
        stored: task.agent_status,
        reported_at: Some(task.agent_status_changed_at.timestamp()),
        last_activity: Some(newest.timestamp()),
    }
}

/// The derived state, with the one check that costs a process: a running card that looks stalled
/// is checked for a commit in its folder, which counts as progress.
pub fn derive(card: &CardFacts, run: Option<&RunFacts>, now: i64) -> RunStateInfo {
    let policy = Policy {
        now,
        stall_secs: stall_secs(),
    };
    let info = derive_run_state(card, run, &policy);
    if info.reason != Some(RunReason::Stalled) {
        return info;
    }
    let Some(commit) = run
        .and_then(|run| run.workspace_path.as_deref())
        .and_then(|path| latest_commit_secs(Path::new(path)))
    else {
        return info;
    };
    let mut seen = card.clone();
    seen.last_activity = Some(seen.last_activity.map_or(commit, |at| at.max(commit)));
    derive_run_state(&seen, run, &policy)
}

/// When the newest commit of the folder's checked-out branch was made.
fn latest_commit_secs(folder: &Path) -> Option<i64> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["log", "-1", "--format=%ct"])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().parse().ok())
        .flatten()
}

/// The derived state of each of `tasks` the board has a run for, by card number: the one
/// derivation every reader uses. The server's sweep keeps its result for the Summary, a card's
/// detail, and the resume note; a command line process (`agboard ls` and `show`, the hook, the
/// progress table) and the server's own reads of a card make it from a fresh read of the facts.
/// A card without a run from the board is not in it: it keeps its stored state.
pub fn derive_cards<'a>(
    facts: &HashMap<CardKey, RunFacts>,
    epics: &HashMap<EpicKey, i64>,
    project: &str,
    tasks: impl IntoIterator<Item = &'a TaskView>,
    now: i64,
) -> HashMap<i64, RunStateInfo> {
    tasks
        .into_iter()
        .filter_map(|task| {
            let run = run_of_card(facts, epics, project, task)?;
            Some((task.id, derive(&card_facts(task), Some(run), now)))
        })
        .collect()
}

/// Put the run state on the views of one project's cards. A database that cannot be read leaves
/// the views as they are, with the stored state.
pub fn overlay_tasks(shared: &Path, project: &ProjectId, tasks: &mut [TaskView]) {
    let database = crate::system::mode::data_dir_of(shared).join(crate::brand::DB_FILE);
    let Some(connection) = open_read_only(&database) else {
        return;
    };
    let files = FileStore::open(shared);
    let Ok(facts) = read_facts(&connection, Some(project.as_str()), Some(&files)) else {
        return;
    };
    let Ok(epics) = read_epic_run_keys(&connection, Some(project.as_str())) else {
        return;
    };
    let states = derive_cards(
        &facts,
        &epics,
        project.as_str(),
        tasks.iter(),
        Utc::now().timestamp(),
    );
    apply_states(tasks, &states);
}

/// Put derived states on the views of one project's cards; a card with none keeps its stored
/// state and carries no `runState`.
pub fn apply_states(tasks: &mut [TaskView], states: &HashMap<i64, RunStateInfo>) {
    for task in tasks {
        if let Some(info) = states.get(&task.id) {
            apply(task, info.clone());
        }
    }
}

/// Put one derived state on a view: for a card the board runs, the state replaces the stored one
/// (`domain::shown_state`).
pub fn apply(task: &mut TaskView, info: RunStateInfo) {
    task.agent_status = crate::domain::shown_state(Some(&info), task.agent_status);
    if let Some(since) = crate::domain::shown_since(Some(&info)) {
        task.agent_status_changed_at = since;
    }
    task.run_state = Some(info);
}

/// Whether the board runs this card now (`domain::is_board_managed`): the newest run of the card
/// or of its epic is open. A database that does not exist has no runs; one that cannot be read is
/// an error, so a report is never let through on a guess.
pub fn is_board_managed(
    shared: &Path,
    project: &ProjectId,
    task_id: i64,
) -> Result<bool, CliError> {
    let task = crate::business::store::reader::read_task_strict(shared, project, task_id)?;
    let database = crate::system::mode::data_dir_of(shared).join(crate::brand::DB_FILE);
    let Some(connection) = open_read_only_checked(&database)? else {
        return Ok(false);
    };
    let facts = read_facts(&connection, Some(project.as_str()), None).map_err(database_error)?;
    let epics = read_epic_run_keys(&connection, Some(project.as_str())).map_err(database_error)?;
    let key = |task_id: i64| (project.as_str().to_owned(), task_id);
    let own = facts.get(&key(task_id));
    let epic = task
        .epic_id
        .and_then(|epic| epics.get(&(project.as_str().to_owned(), epic)))
        .and_then(|run_key| facts.get(&key(*run_key)));
    Ok(crate::domain::is_board_managed(own, epic))
}
