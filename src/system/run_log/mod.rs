//! The provider-neutral conversation log of a run. A provider's own output file is turned
//! into [`LogEvent`]s here, so a screen or an endpoint never reads a provider's format.

mod acp;
mod claude;
mod codex;
mod event;
mod normalizer;
mod notes;
pub mod source;
mod tail;

pub use acp::{
    ACP_LOG_MARKER, TOOL_NAME_META_KEYS, is_acp_marker, normalize_acp, tool_name_in_meta,
};
pub use claude::normalize_claude;
pub use codex::normalize_codex;
pub(crate) use event::cut;
pub use event::{
    INPUT_LIMIT, LogEvent, LogKind, LogStatus, OUTPUT_LIMIT, RunBoundary, ToolCall, ToolOutput,
};
pub use normalizer::{LogProvider, Normalizer};
pub use notes::{NoteEntry, RunNote, notes_path, record_note};
pub use tail::{LINE_LIMIT, LogTail};
