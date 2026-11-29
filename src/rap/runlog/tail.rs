//! Tailing a provider's append-only output file by byte offset.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::PathBuf;

use super::event::{LogEvent, LogKind, LogStatus};
use super::normalizer::{LogProvider, Normalizer};

/// The longest line read, in bytes. A longer line is skipped with a note.
pub const LINE_LIMIT: usize = 1024 * 1024;

/// How many bytes one read takes, so a file is never loaded whole.
const CHUNK: usize = 64 * 1024;

/// Reads the complete lines an output file gained since the last poll and turns them into
/// numbered events. A line still being written is kept for the next poll, a file that does
/// not exist yet reads as empty, and the memory used is bounded by [`LINE_LIMIT`] and one chunk
/// whatever the file size. The events depend only on the file's bytes, never on how the reads
/// were split.
pub struct LogTail {
    path: PathBuf,
    offset: u64,
    /// The start of a line that is not complete yet.
    partial: Vec<u8>,
    /// Inside a line over the limit: its bytes are dropped up to the next newline.
    skipping: bool,
    chunk: usize,
    normalizer: Normalizer,
}

impl LogTail {
    pub fn new(path: PathBuf, provider: LogProvider) -> Self {
        Self::starting_at(path, provider, 0)
    }

    /// A tail whose first event is numbered `next_seq`.
    pub fn starting_at(path: PathBuf, provider: LogProvider, next_seq: u64) -> Self {
        Self {
            path,
            offset: 0,
            partial: Vec::new(),
            skipping: false,
            chunk: CHUNK,
            normalizer: Normalizer::starting_at(provider, next_seq),
        }
    }

    /// Reads in pieces of `chunk` bytes (at least 1); a test uses it to show the split does not
    /// change the events.
    pub fn with_chunk(mut self, chunk: usize) -> Self {
        self.chunk = chunk.max(1);
        self
    }

    /// The number the next event will get.
    pub fn next_seq(&self) -> u64 {
        self.normalizer.next_seq()
    }

    /// The events of the complete lines added since the last call.
    pub fn poll(&mut self) -> io::Result<Vec<LogEvent>> {
        let mut events = Vec::new();
        self.poll_each(|event| events.push(event))?;
        Ok(events)
    }

    /// Like [`poll`](Self::poll), handing each event over as it is made.
    pub fn poll_each(&mut self, mut each: impl FnMut(LogEvent)) -> io::Result<()> {
        let mut file = match File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        file.seek(SeekFrom::Start(self.offset))?;
        let mut buffer = vec![0_u8; self.chunk];
        loop {
            let read = file.read(&mut buffer)?;
            if read == 0 {
                return Ok(());
            }
            self.offset += read as u64;
            for piece in buffer[..read].split_inclusive(|byte| *byte == b'\n') {
                self.feed(piece, &mut each);
            }
        }
    }

    /// Treats the unfinished last line as complete. Call it once the writer is gone, so a last
    /// line with no newline is not lost.
    pub fn finish(&mut self, mut each: impl FnMut(LogEvent)) {
        if !self.skipping && !self.partial.is_empty() {
            let line = std::mem::take(&mut self.partial);
            self.line(&line, &mut each);
        }
        self.partial.clear();
        self.skipping = false;
    }

    fn feed(&mut self, piece: &[u8], each: &mut impl FnMut(LogEvent)) {
        let complete = piece.ends_with(b"\n");
        let body = piece.strip_suffix(b"\n").unwrap_or(piece);
        if self.skipping {
            if complete {
                self.skipping = false;
                self.note_skipped(each);
            }
            return;
        }
        if self.partial.len() + body.len() > LINE_LIMIT {
            self.partial.clear();
            if complete {
                self.note_skipped(each);
            } else {
                self.skipping = true;
            }
            return;
        }
        self.partial.extend_from_slice(body);
        if complete {
            let line = std::mem::take(&mut self.partial);
            self.line(&line, each);
        }
    }

    fn line(&mut self, bytes: &[u8], each: &mut impl FnMut(LogEvent)) {
        let text = String::from_utf8_lossy(bytes);
        for event in self.normalizer.push_line(text.trim_end_matches('\r')) {
            each(event);
        }
    }

    fn note_skipped(&mut self, each: &mut impl FnMut(LogEvent)) {
        let mut note = LogEvent::new(LogKind::Status, None);
        note.status = Some(LogStatus::Error);
        note.detail = Some("A line over 1 MB was skipped.".to_owned());
        each(self.normalizer.number(note));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const SESSION: &str = include_str!("../../../tests/fixtures/runlog/claude-session.jsonl");

    fn whole(path: &std::path::Path) -> Vec<LogEvent> {
        LogTail::new(path.to_path_buf(), LogProvider::Claude)
            .poll()
            .unwrap()
    }

    #[test]
    fn one_byte_reads_give_the_same_events_as_one_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jsonl");
        std::fs::write(&path, SESSION).unwrap();
        let bytes = LogTail::new(path.clone(), LogProvider::Claude)
            .with_chunk(1)
            .poll()
            .unwrap();
        assert!(!bytes.is_empty());
        assert_eq!(whole(&path), bytes);
    }

    #[test]
    fn a_growing_file_yields_each_event_once_and_keeps_a_partial_line() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jsonl");
        let mut tail = LogTail::new(path.clone(), LogProvider::Claude);
        assert!(tail.poll().unwrap().is_empty(), "a missing file is empty");
        std::fs::write(&path, SESSION).unwrap();
        let all = whole(&path);
        std::fs::remove_file(&path).unwrap();
        let mut seen = Vec::new();
        let mut file = File::create(&path).unwrap();
        for piece in SESSION.as_bytes().chunks(37) {
            file.write_all(piece).unwrap();
            seen.extend(tail.poll().unwrap());
        }
        assert_eq!(seen, all);
    }

    #[test]
    fn a_line_over_the_limit_is_skipped_with_a_note() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jsonl");
        let mut text = "x".repeat(LINE_LIMIT + 10);
        text.push('\n');
        text.push_str(SESSION);
        std::fs::write(&path, &text).unwrap();
        let events = LogTail::new(path.clone(), LogProvider::Claude)
            .with_chunk(100_000)
            .poll()
            .unwrap();
        assert_eq!(events[0].status, Some(LogStatus::Error));
        assert!(events.len() > 1);
        let small = LogTail::new(path, LogProvider::Claude)
            .with_chunk(7)
            .poll()
            .unwrap();
        assert_eq!(events, small);
    }
}
