//! Putting the derived run state on the views a caller reads.

use std::path::Path;

use chrono::Utc;

use super::facts::{open_read_only, read_epic_run_keys, read_facts, run_of_card};
use crate::domain::{
    CardFacts, Policy, ProjectId, RunFacts, RunReason, RunStateInfo, derive_run_state,
};
use crate::file_store::FileStore;
use crate::file_store::model::TaskView;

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

/// Put the run state on the views of one project's cards. A database that cannot be read leaves
/// the views as they are, with the stored state.
pub fn overlay_tasks(shared: &Path, project: &ProjectId, tasks: &mut [TaskView]) {
    let database = crate::mode::data_dir_of(shared).join(crate::brand::DB_FILE);
    let Some(connection) = open_read_only(&database) else {
        return;
    };
    let files = FileStore::open(shared);
    let limit = |project: &str, agent: &str| {
        let project = project.parse::<ProjectId>().ok()?;
        let agent = files.registered_agent(&project, agent).ok().flatten()?;
        Some(agent.max_sessions.get())
    };
    let Ok(facts) = read_facts(&connection, Some(project.as_str()), &limit) else {
        return;
    };
    let Ok(epics) = read_epic_run_keys(&connection, Some(project.as_str())) else {
        return;
    };
    let now = Utc::now().timestamp();
    for task in tasks {
        // A card without a run from the board keeps its stored state and carries no `runState`.
        let Some(run) = run_of_card(&facts, &epics, project.as_str(), task) else {
            continue;
        };
        let info = derive(&card_facts(task), Some(run), now);
        apply(task, info);
    }
}

/// Put one derived state on a view: the state replaces the stored one.
pub fn apply(task: &mut TaskView, info: RunStateInfo) {
    if info.source == crate::domain::StateSource::Scheduler {
        task.agent_status = info.state;
        if let Some(since) = info.since {
            task.agent_status_changed_at = since;
        }
    }
    task.run_state = Some(info);
}

/// Whether the board runs this card: it has a run started from the board, or its epic has, so its
/// run state is derived from the scheduler and nothing a session reports changes it. A card the
/// database cannot be read for counts as not managed.
pub fn is_board_managed(shared: &Path, project: &ProjectId, task_id: i64) -> bool {
    let database = crate::mode::data_dir_of(shared).join(crate::brand::DB_FILE);
    let epic = crate::file_store::reader::read_task_strict(shared, project, task_id)
        .ok()
        .and_then(|task| task.epic_id);
    open_read_only(&database)
        .and_then(|connection| {
            connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM board_runs WHERE project_id = ?1 AND task_id = ?2)
                         OR EXISTS(SELECT 1 FROM epic_runs e JOIN board_runs b
                                     ON b.project_id = e.project_id AND b.task_id = e.run_key
                                   WHERE e.project_id = ?1 AND e.epic_id = ?3)",
                    rusqlite::params![project.as_str(), task_id, epic],
                    |row| row.get::<_, bool>(0),
                )
                .ok()
        })
        .unwrap_or(false)
}
