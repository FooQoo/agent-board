//! The provider-neutral conversation log of a run. A provider's own output file is turned
//! into [`LogEvent`]s here, so a screen or an endpoint never reads a provider's format.

mod claude;
mod event;

pub use claude::{Normalizer, normalize_claude};
pub use event::{INPUT_LIMIT, LogEvent, LogKind, LogStatus, OUTPUT_LIMIT, ToolCall, ToolOutput};
