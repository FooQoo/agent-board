//! The provider-neutral conversation log of a run. A provider's own output file is turned
//! into [`LogEvent`]s here, so a screen or an endpoint never reads a provider's format.

mod claude;
mod codex;
mod event;
mod normalizer;

pub use claude::normalize_claude;
pub use codex::normalize_codex;
pub use event::{INPUT_LIMIT, LogEvent, LogKind, LogStatus, OUTPUT_LIMIT, ToolCall, ToolOutput};
pub use normalizer::{LogProvider, Normalizer};
