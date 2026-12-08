//! The event model shared by every provider's normalizer.

use serde::{Deserialize, Serialize};

use crate::business::decisions::record::DeliveryWay;

/// The longest tool input kept, in bytes.
pub const INPUT_LIMIT: usize = 2 * 1024;
/// The longest tool output kept, in bytes.
pub const OUTPUT_LIMIT: usize = 8 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogKind {
    AssistantText,
    ToolCall,
    ToolResult,
    Status,
    UserNote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogStatus {
    Started,
    Ended,
    Error,
    /// Something the user should know that did not stop the run.
    Warning,
    TurnStarted,
    TurnEnded,
    /// The start of one run in a card's whole log; the event's `boundary` describes the run.
    RunBoundary,
}

/// A tool call: `input` is a short human summary, such as the command or the file path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub input: String,
    pub input_truncated: bool,
    /// The call starts a subagent: its work is in the events that name this call in
    /// `parent_tool_id`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub subagent: bool,
    /// The card a subagent was started for, read from its description (`Card #12: ...`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<i64>,
}

/// The output of a tool call, cut at [`OUTPUT_LIMIT`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolOutput {
    pub tool_id: String,
    pub output: String,
    pub truncated: bool,
    pub total_bytes: usize,
    pub is_error: bool,
}

/// Where one run of a card begins in the card's whole log, and how that run went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunBoundary {
    pub work_id: i64,
    /// The position among the card's runs, from 1.
    pub run: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    /// Absent while the run is going and when it never reported an end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i64>,
    /// The run continued a provider session an earlier run saved.
    pub resumed: bool,
    /// The user stopped the run.
    pub stopped: bool,
    /// What the run used (see `system::runs::usage::view`), absent when no attempt recorded it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<serde_json::Value>,
}

/// One event of the conversation. Only the fields of its `kind` are present.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEvent {
    pub seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts: Option<String>,
    pub kind: LogKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<ToolCall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<ToolOutput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<LogStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// The id of the note a `user_note` event shows, the `id` of the entry in the card's note
    /// list. Absent on events from before notes carried an id and on every other kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_id: Option<String>,
    /// How the note of a `user_note` event reached the agent: typed into the live session, or
    /// handed to the run it started (`resume`, `brief`). Absent on older notes and every other kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_way: Option<DeliveryWay>,
    /// What a `run_boundary` event stands for; absent on every other kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boundary: Option<RunBoundary>,
    /// The subagent call this event belongs to, when a subagent did the work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_tool_id: Option<String>,
}

impl LogEvent {
    pub(crate) fn new(kind: LogKind, ts: Option<&str>) -> Self {
        Self {
            seq: 0,
            ts: ts.map(str::to_owned),
            kind,
            text: None,
            tool: None,
            result: None,
            status: None,
            detail: None,
            note_id: None,
            note_way: None,
            boundary: None,
            parent_tool_id: None,
        }
    }
}

/// Cuts `text` to at most `limit` bytes on a character boundary. Returns the kept text and
/// whether anything was cut.
pub(crate) fn cut(text: &str, limit: usize) -> (&str, bool) {
    if text.len() <= limit {
        return (text, false);
    }
    let mut end = limit;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (&text[..end], true)
}
