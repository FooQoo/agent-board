//! The stateful numbering of one output file, for any provider.

use super::acp::{chunk_text, is_acp_marker, text_event};
use super::event::LogEvent;
use super::{normalize_acp, normalize_claude, normalize_codex};

/// The provider whose output file is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogProvider {
    #[default]
    Claude,
    Codex,
    /// The raw JSON-RPC log the ACP client writes (its first line names the format).
    Acp,
}

/// Numbers the events of one output file in order. The number depends only on the lines fed
/// so far, never on how the file was split into reads.
#[derive(Debug, Default)]
pub struct Normalizer {
    provider: LogProvider,
    next_seq: u64,
    /// A line has been fed, so the marker of an ACP log can only be the very first one.
    started: bool,
    /// The agent text of an ACP message so far: its chunks are joined into one event.
    pending_text: String,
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
            started: false,
            pending_text: String::new(),
        }
    }

    /// A normalizer whose first event gets number `next_seq`, for the next attempt of a run.
    pub fn starting_at(provider: LogProvider, next_seq: u64) -> Self {
        Self {
            provider,
            next_seq,
            started: false,
            pending_text: String::new(),
        }
    }

    /// The number the next event will get.
    pub fn next_seq(&self) -> u64 {
        self.next_seq
    }

    /// Numbers an event made outside a line, such as a note that a line was skipped.
    pub fn number(&mut self, mut event: LogEvent) -> LogEvent {
        event.seq = self.next_seq;
        self.next_seq += 1;
        event
    }

    /// The events of one complete line, numbered. A line that is not understood adds none.
    pub fn push_line(&mut self, line: &str) -> Vec<LogEvent> {
        // A log that starts with the ACP marker is ACP, whichever provider it was started for.
        let first = !std::mem::replace(&mut self.started, true);
        if first && is_acp_marker(line) {
            self.provider = LogProvider::Acp;
            return Vec::new();
        }
        let mut events = match self.provider {
            LogProvider::Claude => normalize_claude(line),
            LogProvider::Codex => normalize_codex(line),
            LogProvider::Acp => {
                if let Some(chunk) = chunk_text(line) {
                    self.pending_text.push_str(&chunk);
                    return Vec::new();
                }
                let mut events = self.take_text();
                events.extend(normalize_acp(line));
                events
            }
        };
        self.number_all(&mut events);
        events
    }

    /// The events still held back once the writer is gone: the last message of an ACP log.
    pub fn finish(&mut self) -> Vec<LogEvent> {
        let mut events = self.take_text();
        self.number_all(&mut events);
        events
    }

    fn take_text(&mut self) -> Vec<LogEvent> {
        let text = std::mem::take(&mut self.pending_text);
        text_event(&text).into_iter().collect()
    }

    fn number_all(&mut self, events: &mut [LogEvent]) {
        for event in events {
            event.seq = self.next_seq;
            self.next_seq += 1;
        }
    }
}
