//! The Stop hook: at the end of a turn, runs the rules of the nudge registry
//! (`crate::business::progress::nudge`) that apply at the turn end, and blocks the turn once, with
//! the checklist, when any gives a reminder. Every failure means "do nothing":
//! this hook must never fail a turn.

use std::path::Path;

use super::hook_state;
use crate::business::progress::nudge::{self, Facts, Kind, Lang, RULES};
use crate::business::progress::{self, Include};
use crate::business::store::FileStore;
use crate::clock::{Clock, SystemClock};
use crate::domain::{ProjectId, validate_project_name};

/// The fields of a Stop event's input the rules use.
#[derive(serde::Deserialize, Default)]
pub(crate) struct StopFields {
    #[serde(default)]
    pub stop_hook_active: Option<bool>,
    #[serde(default)]
    pub last_assistant_message: Option<String>,
    #[serde(default)]
    pub transcript_path: Option<String>,
    /// Codex only: the active turn.
    #[serde(default)]
    pub turn_id: Option<String>,
}

/// The Stop event: `None` (let the turn end) unless the folder, or the
/// project named with `--project`, is bound to a project. Any failure is
/// `None`.
pub(crate) fn run_hook(
    shared: &Path,
    project: Option<&str>,
    cwd: Option<&serde_json::Value>,
    input: &StopFields,
    session_id: Option<&str>,
) -> Option<String> {
    if input.stop_hook_active == Some(true) {
        return None;
    }
    let store = FileStore::open(shared);
    let meta = if let Some(name) = project {
        store
            .project_by_name(&validate_project_name(name).ok()?)
            .ok()?
    } else {
        let folder = super::hook::folder_or_none(cwd)?;
        crate::system::worktree::folders::resolve_binding(&store, &folder)
            .ok()??
            .project
    };
    run(input, shared, &meta.id, session_id)
}

/// The hook's output for a bound project, or `None` to let the turn end.
pub(crate) fn run(
    input: &StopFields,
    shared: &Path,
    project: &ProjectId,
    session_id: Option<&str>,
) -> Option<String> {
    if input.stop_hook_active == Some(true) {
        return None;
    }
    let store = FileStore::open(shared);
    let turn = input
        .transcript_path
        .as_deref()
        .and_then(|path| nudge::read_turn(path, input.turn_id.as_deref()));
    let now = SystemClock.now();
    let snapshot = crate::system::runs::state::view::board(&store, project).ok();
    // A session the board started for cards is checked against those cards only, as the table
    // the hook adds to its context is; any other session is checked against the whole board.
    let scope = crate::business::store::session_secret::session_scope(shared, project)
        .filter(|scope| scope.cards.is_some());
    let progress = snapshot.as_ref().map(|snapshot| {
        progress::build_scoped(
            snapshot,
            store.shared_dir(),
            now,
            Include::default(),
            None,
            scope.as_ref(),
        )
    });
    let facts = Facts {
        progress: progress.as_ref(),
        turn: turn.as_ref(),
        message: input.last_assistant_message.as_deref(),
        now,
        lang: Lang::from_locale(progress.as_ref().and_then(|p| p.locale.as_deref())),
        board_session: nudge::in_board_session(),
        planning_session: in_planning_session(&store, project),
        orchestrator_session: in_orchestrator_chat(&store, project),
    };
    let paused: Vec<i64> = snapshot.as_ref().map_or_else(Vec::new, |snapshot| {
        snapshot
            .tasks
            .iter()
            .filter(|task| pause_explained(task))
            .map(|task| task.id)
            .collect()
    });
    let session = session_id
        .map(super::session_key::claude_key)
        .zip(shared.parent());
    let mut state = session
        .as_ref()
        .map(|(key, dir)| hook_state::load(dir, key))
        .unwrap_or_default();
    let mut items = nudge::turn_end_reminders(&facts, RULES);
    // The same "start task N" is never asked twice in a session, and never for
    // a task whose pause already has its reason recorded.
    items.retain(|item| {
        item.rule != "next-task"
            || item
                .task_id
                .is_none_or(|id| !paused.contains(&id) && !state.next_task_sent.contains(&id))
    });
    let sent: Vec<i64> = items
        .iter()
        .filter(|item| item.rule == "next-task")
        .filter_map(|item| item.task_id)
        .collect();
    let out = render(facts.lang, &items);
    if out.is_some()
        && !sent.is_empty()
        && let Some((key, dir)) = &session
    {
        state.next_task_sent.extend(sent);
        hook_state::save(dir, key, &state);
    }
    out
}

/// A paused task whose latest history entry was written after the pause: its
/// reason is recorded, so there is nothing to start.
/// Whether this process belongs to the planning session the board launched for a request: its
/// connection secret opens a connection of a request's planning run.
fn in_planning_session(store: &FileStore, project: &ProjectId) -> bool {
    let Some(secret) = crate::business::store::session_secret::load_secret() else {
        return false;
    };
    store
        .verify_connection(project, &secret, SystemClock.now())
        .is_ok_and(|verified| {
            matches!(
                verified.run,
                Some(crate::business::store::RunScope::Request { .. })
            )
        })
}

/// Whether this process belongs to a chat the user approved as an orchestrator of `project`:
/// the chat found above the hook kept a secret that opens an active orchestrator connection. A
/// session the board launched is never one.
fn in_orchestrator_chat(store: &FileStore, project: &ProjectId) -> bool {
    if crate::business::store::session_secret::load_secret().is_some() {
        return false;
    }
    let Some(data_dir) = store.shared_dir().parent() else {
        return false;
    };
    let Ok((identity, _)) = crate::agent::orchestrator_identity::detect() else {
        return false;
    };
    crate::agent::orchestrator_identity::load_secret(data_dir, &identity).is_some_and(|secret| {
        store
            .orchestrator_connection_of(project, &secret)
            .is_ok_and(|connection| connection.is_some())
    })
}

fn pause_explained(task: &crate::business::store::model::TaskView) -> bool {
    task.agent_status == crate::domain::RunState::Paused
        && task
            .history
            .iter()
            .map(|entry| entry.at)
            .max()
            .is_some_and(|at| at > task.agent_status_changed_at)
}

/// Runs every rule shown at the turn end; one block with the checklist, or
/// `None` when no rule has an item. Items the hook confirmed (`NG`) are listed apart from items
/// the agent must judge (`[ ]`).
#[cfg(test)]
pub(crate) fn decide(facts: &Facts, rules: &[nudge::Rule]) -> Option<String> {
    render(facts.lang, &nudge::turn_end_reminders(facts, rules))
}

/// The block for `items`, or `None` when there are none.
fn render(lang: Lang, items: &[nudge::Reminder]) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    let lines = |kind: Kind, mark: &str| -> Vec<String> {
        items
            .iter()
            .filter(|i| i.kind == kind)
            .map(|i| format!("- {mark}{}", i.text))
            .collect()
    };
    let mut reason = String::from(lang.pick(
        "Agent Board turn-end checklist. Items under 'Found' are confirmed by the hook; handle them. Items under 'Check' are triggered by this turn; handle those that apply and ignore the rest.",
        "Agent Board のターン終了チェックリスト。「見つかったこと」はフックが確認した項目なので、対応してください。「確認すること」はこのターンで該当しうる項目なので、当てはまるものに対応し、当てはまらないものは無視してください。",
    ));
    for (title, body) in [
        (
            lang.pick("Found:", "見つかったこと:"),
            lines(Kind::Definite, "NG: "),
        ),
        (
            lang.pick("Check:", "確認すること:"),
            lines(Kind::Check, "[ ] "),
        ),
    ] {
        if !body.is_empty() {
            reason.push_str(&format!("\n\n{title}\n{}", body.join("\n")));
        }
    }
    Some(serde_json::json!({"decision": "block", "reason": reason}).to_string())
}

#[cfg(test)]
mod tests;
