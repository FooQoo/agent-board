//! What the earlier runs of a card did, written into the first message of a new session that
//! cannot resume the saved one: another agent runs now, or the saved session could not be
//! opened. An agent cannot take over another's session, so the board hands over what it keeps itself:
//! the provider-neutral log of every earlier run, the state of the card's worktree, and the
//! recent entries of the card's history. The card itself is in the brief already.
//!
//! Everything is bounded: each entry is cut, the conversation keeps its newest entries within
//! [`CONVERSATION_LIMIT`] and drops the oldest first, and secrets are hidden with the rules of
//! the provider recordings. A part that cannot be read is left out; the run starts either way.

use std::collections::VecDeque;
use std::path::Path;

use super::read::Follower;
use crate::business::store::model::HistoryRecord;
use crate::system::execution::hide_secrets;
use crate::system::run_log::{LogEvent, LogKind, LogStatus, cut};
use crate::system::worktree::Mode;
use crate::system::worktree::git::Git;
use crate::system::{runs::RunOwner, store::RuntimeStore};

/// The most bytes the earlier conversation takes; older entries are dropped first.
pub(crate) const CONVERSATION_LIMIT: usize = 12 * 1024;
/// The most bytes one message of the agent or one note keeps.
const TEXT_LIMIT: usize = 1200;
/// The most bytes of a tool call's input, and of its result, that are kept.
const INPUT_LIMIT: usize = 200;
const RESULT_LIMIT: usize = 300;
/// The newest history entries kept.
const HISTORY_LIMIT: usize = 10;
/// The most commits listed, and the most bytes of `git diff --stat` and `git status`.
const COMMIT_LIMIT: usize = 30;
const GIT_TEXT_LIMIT: usize = 3000;

/// Where the parts of a hand-over are read from.
pub(crate) struct HandoffSource<'a> {
    pub store: &'a RuntimeStore,
    /// The folder of the run logs (`<data area>/agboard-logs`).
    pub log_dir: &'a Path,
    pub project: &'a str,
    /// Whose earlier runs are handed over: a card, or the request whose planning it is.
    pub owner: RunOwner,
    pub workspace: &'a Path,
    pub history: &'a [HistoryRecord],
}

/// The hand-over section of the first message, or `None` when nothing could be read.
pub(crate) fn handoff(source: &HandoffSource<'_>) -> Option<String> {
    let conversation = conversation(source);
    let worktree = worktree_state(source);
    let history = recent_history(source.history);
    if conversation.is_none() && worktree.is_none() && history.is_none() {
        return None;
    }
    let mut out = String::from(
        "## What the earlier runs did\n\n\
         The earlier runs of this card were done in another session, which cannot be resumed \
         here (another agent runs now, or the saved session could not be opened), so this \
         session is new. Their work follows: continue from there toward the \
         acceptance conditions, and check what is already done before you repeat any of it. \
         This session works in the same worktree, so their commits and changes are in it.\n\n",
    );
    for part in [worktree, history, conversation].into_iter().flatten() {
        out.push_str(part.trim_end());
        out.push_str("\n\n");
    }
    Some(hide_secrets(&out))
}

/// The earlier conversation of every run of the card, newest entries kept.
pub(crate) fn conversation(source: &HandoffSource<'_>) -> Option<String> {
    let runs = source
        .store
        .owner_runs(source.project, &source.owner)
        .ok()?;
    let mut lines = Lines::new(CONVERSATION_LIMIT);
    for run in &runs {
        let provider = run
            .attempts
            .first()
            .map_or("unknown", |a| a.provider.as_str());
        lines.push(format!("**Run {} ({provider})**", run.ordinal));
        let mut follower = Follower::new(source.log_dir.to_path_buf(), 0);
        follower.advance(&run.attempts, !run.live, &mut |event| {
            if let Some(line) = entry(&event) {
                lines.push(line);
            }
        });
    }
    if lines.entries == 0 {
        return None;
    }
    let mut out = String::from("### The earlier conversation\n\n");
    if lines.omitted > 0 {
        out.push_str(&format!(
            "({} earlier entries are left out.)\n\n",
            lines.omitted
        ));
    }
    for line in &lines.kept {
        out.push_str("- ");
        out.push_str(line);
        out.push('\n');
    }
    Some(out)
}

/// The newest lines within a byte budget.
struct Lines {
    limit: usize,
    bytes: usize,
    kept: VecDeque<String>,
    /// Entries pushed, not counting run headings.
    entries: usize,
    omitted: usize,
}

impl Lines {
    fn new(limit: usize) -> Self {
        Self {
            limit,
            bytes: 0,
            kept: VecDeque::new(),
            entries: 0,
            omitted: 0,
        }
    }

    fn push(&mut self, line: String) {
        if !line.starts_with("**Run ") {
            self.entries += 1;
        }
        self.bytes += line.len();
        self.kept.push_back(line);
        while self.bytes > self.limit && self.kept.len() > 1 {
            if let Some(old) = self.kept.pop_front() {
                self.bytes -= old.len();
                self.omitted += 1;
            }
        }
    }
}

/// One line of the conversation, or `None` for an event that says nothing to the next agent.
/// The work of a subagent is left out; its call and result stand for it.
fn entry(event: &LogEvent) -> Option<String> {
    if event.parent_tool_id.is_some() {
        return None;
    }
    match event.kind {
        LogKind::AssistantText => {
            let text = event.text.as_deref()?.trim();
            (!text.is_empty()).then(|| format!("Agent: {}", indent(&short(text, TEXT_LIMIT))))
        }
        LogKind::UserNote => {
            let text = event.text.as_deref()?.trim();
            Some(format!("User note: {}", indent(&short(text, TEXT_LIMIT))))
        }
        LogKind::ToolCall => {
            let tool = event.tool.as_ref()?;
            let input = one_line(&tool.input, INPUT_LIMIT);
            Some(if input.is_empty() {
                format!("Tool `{}`", tool.name)
            } else {
                format!("Tool `{}`: {input}", tool.name)
            })
        }
        LogKind::ToolResult => {
            let result = event.result.as_ref()?;
            let output = one_line(&result.output, RESULT_LIMIT);
            let label = if result.is_error {
                "Tool error"
            } else {
                "Result"
            };
            (!output.is_empty()).then(|| format!("{label}: {output}"))
        }
        LogKind::Status => {
            if event.status != Some(LogStatus::Error) {
                return None;
            }
            let detail = event.detail.as_deref().or(event.text.as_deref())?;
            Some(format!("Error: {}", one_line(detail, RESULT_LIMIT)))
        }
    }
}

fn short(text: &str, limit: usize) -> String {
    let (kept, cut_off) = cut(text, limit);
    if cut_off {
        format!("{kept} …")
    } else {
        kept.to_owned()
    }
}

/// The text on one line, whitespace runs folded, cut at `limit`.
fn one_line(text: &str, limit: usize) -> String {
    let folded = text.split_whitespace().collect::<Vec<_>>().join(" ");
    short(&folded, limit)
}

/// Continuation lines indented under their list item.
fn indent(text: &str) -> String {
    text.replace('\n', "\n  ")
}

/// The branch, its commits, and its changes against the base the worktree was cut from.
fn worktree_state(source: &HandoffSource<'_>) -> Option<String> {
    let git = Git::new(source.workspace);
    let branch = git.run(&["rev-parse", "--abbrev-ref", "HEAD"]).ok()?;
    // Only a card or an epic has a worktree of its own, cut from a base; a request plans in the
    // project's folder.
    let row = match &source.owner {
        RunOwner::Card(task_id) | RunOwner::Epic(task_id) => source
            .store
            .worktree_of(source.project, *task_id)
            .ok()
            .flatten()
            .filter(|row| row.mode == Mode::Worktree && !row.base_sha.is_empty()),
        RunOwner::Request(_) => None,
    };
    let mut out = format!("### The worktree\n\nBranch: `{}`", branch.trim());
    if let Some(row) = &row {
        out.push_str(&format!(", cut from `{}`", row.base_ref));
    }
    out.push_str(".\n\n");
    if let Some(row) = &row {
        let range = format!("{}..HEAD", row.base_sha);
        let count = COMMIT_LIMIT.to_string();
        if let Ok(log) = git.run(&["log", "--format=%h %s", "-n", &count, &range]) {
            out.push_str(&block("Commits on the branch, newest first", &log));
        }
        if let Ok(stat) = git.run(&["diff", "--stat", &row.base_sha]) {
            out.push_str(&block(
                "Changes against the base, committed or not (`git diff --stat`)",
                &stat,
            ));
        }
    }
    if let Ok(status) = git.run(&["status", "--short"]) {
        out.push_str(&block(
            "Uncommitted changes (`git status --short`)",
            &status,
        ));
    }
    Some(out)
}

fn block(title: &str, body: &str) -> String {
    let body = body.trim_end();
    if body.trim().is_empty() {
        return format!("{title}: none.\n\n");
    }
    let body = short(body, GIT_TEXT_LIMIT).replace("```", "'''");
    format!("{title}:\n\n```\n{body}\n```\n\n")
}

/// The newest entries of the card's history, oldest first.
fn recent_history(history: &[HistoryRecord]) -> Option<String> {
    if history.is_empty() {
        return None;
    }
    let from = history.len().saturating_sub(HISTORY_LIMIT);
    let mut out = String::from("### Recent card history\n\n");
    for record in &history[from..] {
        out.push_str(&format!(
            "- {}: {}\n",
            crate::clock::format_utc(record.at),
            one_line(&record.reason, TEXT_LIMIT)
        ));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::run_log::{ToolCall, ToolOutput};

    fn event(kind: LogKind) -> LogEvent {
        LogEvent::new(kind, None)
    }

    #[test]
    fn each_kind_becomes_a_short_line_and_noise_is_left_out() {
        let mut said = event(LogKind::AssistantText);
        said.text = Some("I fixed it.\nNext the tests.".into());
        assert_eq!(
            entry(&said).unwrap(),
            "Agent: I fixed it.\n  Next the tests."
        );

        let mut call = event(LogKind::ToolCall);
        call.tool = Some(ToolCall {
            id: "t1".into(),
            name: "Bash".into(),
            input: "cargo   test\n--all".into(),
            input_truncated: false,
            subagent: false,
            card_id: None,
        });
        assert_eq!(entry(&call).unwrap(), "Tool `Bash`: cargo test --all");

        let mut result = event(LogKind::ToolResult);
        result.result = Some(ToolOutput {
            tool_id: "t1".into(),
            output: "x".repeat(1000),
            truncated: false,
            total_bytes: 1000,
            is_error: true,
        });
        let line = entry(&result).unwrap();
        assert!(line.starts_with("Tool error: xxx"));
        assert!(line.len() < 320, "{}", line.len());

        let mut note = event(LogKind::UserNote);
        note.text = Some("Use the new API.".into());
        assert_eq!(entry(&note).unwrap(), "User note: Use the new API.");

        let mut started = event(LogKind::Status);
        started.status = Some(LogStatus::TurnStarted);
        assert!(entry(&started).is_none());

        let mut inner = said.clone();
        inner.parent_tool_id = Some("t9".into());
        assert!(entry(&inner).is_none());
    }

    #[test]
    fn the_oldest_lines_go_first_when_the_budget_is_spent() {
        let mut lines = Lines::new(25);
        for n in 0..10 {
            lines.push(format!("line {n}"));
        }
        assert_eq!(lines.entries, 10);
        assert!(lines.omitted > 0);
        assert!(lines.bytes <= 25);
        assert_eq!(lines.kept.back().unwrap(), "line 9");
        assert!(!lines.kept.iter().any(|l| l == "line 0"));
    }

    #[test]
    fn the_history_keeps_its_newest_entries() {
        let at = chrono::Utc::now();
        let history: Vec<HistoryRecord> = (0..15)
            .map(|n| HistoryRecord {
                at,
                reason: format!("step {n}"),
                by: None,
            })
            .collect();
        let text = recent_history(&history).unwrap();
        assert!(!text.contains("step 4\n"));
        assert!(text.contains("step 5\n"));
        assert!(text.contains("step 14\n"));
        assert!(recent_history(&[]).is_none());
    }
}
