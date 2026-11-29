//! The stateful numbering of one output file, for any provider.

use super::event::LogEvent;
use super::{normalize_claude, normalize_codex};

/// The provider whose output file is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogProvider {
    #[default]
    Claude,
    Codex,
}

/// Numbers the events of one output file in order. The number depends only on the lines fed
/// so far, never on how the file was split into reads.
#[derive(Debug, Default)]
pub struct Normalizer {
    provider: LogProvider,
    next_seq: u64,
}

impl Normalizer {
    /// A normalizer for Claude Code output.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn for_provider(provider: LogProvider) -> Self {
        Self {
            provider,
            next_seq: 0,
        }
    }

    /// The events of one complete line, numbered. A line that is not understood adds none.
    pub fn push_line(&mut self, line: &str) -> Vec<LogEvent> {
        let mut events = match self.provider {
            LogProvider::Claude => normalize_claude(line),
            LogProvider::Codex => normalize_codex(line),
        };
        for event in &mut events {
            event.seq = self.next_seq;
            self.next_seq += 1;
        }
        events
    }
}
