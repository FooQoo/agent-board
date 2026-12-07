//! The agent hook: adds the project's read-only progress table to an agent's
//! context, or says plainly that it could not.

use std::io::Read;
use std::path::{Path, PathBuf};

pub(crate) use super::hook_output::output;

use super::hook_state::{self, SessionState};
use crate::system::runs::board_context::{Context, Failure, error_context, progress_context};
use crate::{business::progress::Include, domain::ProjectId};

/// Run the hook for an explicitly named project, or infer it from the nearest
/// registered ancestor of the `cwd` supplied in the hook input. When the input
/// has no `cwd`, the process working directory is used.
///
/// The hook returns the same progress data as `agboard progress --json`. It
/// changes no board file except to mark a note it hands over, and never builds a shell command from hook input.
pub fn run(
    agent: &str,
    input: &mut dyn Read,
    shared: &Path,
    project: Option<&str>,
) -> Option<String> {
    run_with(agent, input, shared, project, Include::default())
}

/// [`run`] with the extra progress sections named by `include`.
pub fn run_with(
    agent: &str,
    input: &mut dyn Read,
    shared: &Path,
    project: Option<&str>,
    include: Include,
) -> Option<String> {
    run_reporting(agent, input, shared, project, include).output
}

/// What the hook printed, and the project whose progress table it found.
pub struct HookRun {
    pub output: Option<String>,
    /// A progress table was produced: the agent is working on this board.
    pub board: Option<ProjectId>,
    /// The hook event the input named, when it was an allowed one.
    pub event: Option<String>,
}

/// [`run_with`], also saying whether a progress table was produced, so the
/// command line can start the server for the agent's board.
pub fn run_reporting(
    agent: &str,
    input: &mut dyn Read,
    shared: &Path,
    project: Option<&str>,
    include: Include,
) -> HookRun {
    let mut board = None;
    let mut event = None;
    let output = hook_output(
        agent,
        input,
        shared,
        project,
        include,
        &orchestrator_connection,
        &mut board,
        &mut event,
    );
    HookRun {
        output,
        board,
        event,
    }
}

/// The fields of the hook input the hook uses. Every other field, the tool
/// input and result included, is skipped.
#[derive(serde::Deserialize)]
struct HookInput {
    #[serde(default)]
    hook_event_name: Option<serde_json::Value>,
    #[serde(default)]
    cwd: Option<serde_json::Value>,
    #[serde(default)]
    session_id: Option<String>,
    #[serde(flatten)]
    stop: super::stop::StopFields,
}

/// The id of the approved orchestrator connection of `project` that the chat above this hook
/// holds, if any.
fn orchestrator_connection(shared: &Path, project: &ProjectId) -> Option<String> {
    let store = crate::business::store::FileStore::open(shared);
    super::orchestrator_chat::connection(&store, project).map(|connection| connection.id)
}

/// Finds the orchestrator connection of a project for the chat above the hook.
type OrchestratorOf<'a> = &'a dyn Fn(&Path, &ProjectId) -> Option<String>;

#[allow(clippy::too_many_arguments)]
fn hook_output(
    agent: &str,
    input: &mut dyn Read,
    shared: &Path,
    project: Option<&str>,
    include: Include,
    orchestrator: OrchestratorOf<'_>,
    board: &mut Option<ProjectId>,
    seen_event: &mut Option<String>,
) -> Option<String> {
    // The input is read to the end whatever its size: it comes from the local
    // agent, and after a large tool result (an image, a long command output)
    // it is large through no fault of the board. Only two fields are used;
    // the tool input and result are skipped without being kept.
    let mut bytes = Vec::new();
    if input.read_to_end(&mut bytes).is_err() {
        return Some(output(
            "PostToolUse",
            &error_context(&Failure::new(
                "invalid_hook_input",
                "Hook input could not be read.",
            )),
        ));
    }
    let Ok(input) = serde_json::from_slice::<HookInput>(&bytes) else {
        return Some(output(
            "PostToolUse",
            &error_context(&Failure::new(
                "invalid_hook_input",
                "Hook input was not valid JSON.",
            )),
        ));
    };
    let event = input
        .hook_event_name
        .as_ref()
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if event == "Stop" && matches!(agent, "claude" | "codex") {
        return super::stop::run_hook(
            shared,
            project,
            input.cwd.as_ref(),
            &input.stop,
            input.session_id.as_deref(),
        );
    }
    let allowed = match agent {
        "claude" => matches!(event, "PostToolUse" | "PostToolUseFailure" | "SessionStart"),
        "codex" => matches!(event, "PostToolUse" | "SessionStart"),
        _ => false,
    };
    if !allowed {
        return None;
    }
    *seen_event = Some(event.to_string());
    let folder = || hook_folder(input.cwd.as_ref());
    let context = match progress_context(shared, project, folder, include) {
        Ok(Some(found)) => {
            *board = Some(found.project.clone());
            // The planning session the board launched for a request runs without the board's
            // hooks: its first message carries the progress table once, and nothing is added
            // after it, not even the plugin's update notice.
            let store = crate::business::store::FileStore::open(shared);
            if super::stop::in_planning_session(&store, &found.project) {
                *seen_event = None;
                return None;
            }
            // Only a session with an ID can be remembered; any other gets every table.
            let session = input
                .session_id
                .as_deref()
                .map(super::session_key::claude_key);
            // Notes the person sent to this session's cards are handed over whatever the
            // table says: they are marked delivered, so each is shown once.
            let notes = super::hook_notes::take(shared, &found.project);
            // New tasks that could not be loaded are told to an approved orchestrator chat of
            // the project, once per connection. The chat is looked for only when there are some.
            let load_errors = if found.load_errors.is_empty() {
                None
            } else {
                orchestrator(shared, &found.project).and_then(|connection| {
                    shared.parent().and_then(|data_dir| {
                        super::load_error_notes::notice(
                            data_dir,
                            &connection,
                            &found.load_errors,
                            std::time::SystemTime::now(),
                        )
                    })
                })
            };
            let table = match (session, shared.parent()) {
                (Some(key), Some(data_dir)) => {
                    remember(data_dir, &key, event, &found).then_some(found.text)
                }
                _ => Some(found.text),
            };
            let parts: Vec<String> = [table, notes, load_errors].into_iter().flatten().collect();
            if parts.is_empty() {
                return None;
            }
            parts.join("\n\n")
        }
        // A readable folder with no bound ancestor is not an error: say nothing.
        Ok(None) => return None,
        Err(failure) => error_context(&failure),
    };
    Some(output(event, &context))
}

/// Records what this table tells the session, and says whether it is worth
/// adding: always at the start of a session, afterwards only when the board
/// changed or a reminder appeared that the session has not been shown.
fn remember(data_dir: &Path, key: &str, event: &str, found: &Context) -> bool {
    let start = event == "SessionStart";
    let mut state = if start {
        hook_state::prune(data_dir, std::time::SystemTime::now());
        SessionState::default()
    } else {
        hook_state::load(data_dir, key)
    };
    let news = start || state.has_news(&found.version, &found.reminders);
    state.version = Some(found.version.clone());
    state.reminders = found.reminders.clone();
    hook_state::save(data_dir, key, &state);
    news
}

/// Adds a SessionStart `notice` to the hook's `output`. With no output (an
/// unbound folder) the notice is the whole output.
pub fn with_session_notice(output: Option<String>, notice: Option<String>) -> Option<String> {
    let Some(notice) = notice else {
        return output;
    };
    let Some(output) = output else {
        return Some(self::output("SessionStart", &notice));
    };
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&output) else {
        return Some(output);
    };
    let Some(specific) = value.get_mut("hookSpecificOutput") else {
        return Some(output);
    };
    let context = specific
        .get("additionalContext")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    specific["additionalContext"] = serde_json::Value::String(format!("{context}\n\n{notice}"));
    Some(value.to_string())
}

/// [`hook_folder`] for the Stop hook, which skips instead of reporting.
pub(super) fn folder_or_none(cwd: Option<&serde_json::Value>) -> Option<PathBuf> {
    hook_folder(cwd).ok()
}

/// The folder the hook runs for: a non-empty absolute `cwd` from the input, or
/// the process folder when the input gives none (missing, null, or empty). A
/// value that cannot be used is reported, never taken for "no folder".
pub(super) fn hook_folder(input_cwd: Option<&serde_json::Value>) -> Result<PathBuf, Failure> {
    let unavailable = |what: String| Failure::new("hook_cwd_unavailable", what);
    let given = match input_cwd {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(text)) if text.is_empty() => None,
        Some(serde_json::Value::String(text)) => Some(PathBuf::from(text)),
        Some(_) => {
            return Err(Failure::new(
                "invalid_hook_input",
                "Hook input cwd must be a string.",
            ));
        }
    };
    let path = match given {
        Some(path) if !path.is_absolute() => {
            return Err(Failure::new(
                "invalid_hook_input",
                "Hook input cwd must be an absolute path.",
            ));
        }
        Some(path) => path,
        None => std::env::current_dir()
            .map_err(|e| unavailable(format!("The current folder is not available: {e}")))?,
    };
    let canonical = std::fs::canonicalize(&path).map_err(|e| {
        unavailable(format!(
            "The folder {} cannot be resolved: {e}",
            path.display()
        ))
    })?;
    std::fs::read_dir(&canonical)
        .map_err(|e| unavailable(format!("The folder {} cannot be read: {e}", path.display())))?;
    Ok(canonical)
}

#[cfg(test)]
mod load_error_tests;
