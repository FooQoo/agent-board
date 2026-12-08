//! Tailing a provider's append-only output file by byte offset.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::PathBuf;

use super::event::{LogEvent, LogKind, LogStatus};
use super::normalizer::{LogProvider, Normalizer};
use super::notes::{RunNote, read_notes};
use crate::foundation::lang::Lang;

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
    /// Bytes fed so far, and where the line being read began.
    fed: u64,
    line_start: u64,
    /// The notes sent to the session, read from the file beside the output.
    notes_path: Option<PathBuf>,
    notes_seen: usize,
    pending: VecDeque<RunNote>,
    /// The language of the note on a skipped line.
    lang: Lang,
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
            fed: 0,
            line_start: 0,
            notes_path: None,
            notes_seen: 0,
            pending: VecDeque::new(),
            lang: Lang::En,
        }
    }

    /// Writes the note on a skipped line in `lang`, the board's language.
    #[must_use]
    pub fn with_lang(mut self, lang: Lang) -> Self {
        self.lang = lang;
        self
    }

    /// Also reads the notes recorded in `path` and puts each one among the events where it was
    /// sent: after the output lines that were complete when it was delivered.
    pub fn with_notes(mut self, path: PathBuf) -> Self {
        self.notes_path = Some(path);
        self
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
        // The notes are read before the output, so a note is never newer than the lines read.
        self.load_notes();
        self.flush_notes(self.line_start, &mut each);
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
                self.flush_notes(self.line_start, &mut each);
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
        self.load_notes();
        if !self.skipping && !self.partial.is_empty() {
            let line = std::mem::take(&mut self.partial);
            self.flush_notes(self.line_start, &mut each);
            self.line(&line, &mut each);
        }
        self.partial.clear();
        self.skipping = false;
        for event in self.normalizer.finish() {
            each(event);
        }
        self.flush_notes(u64::MAX, &mut each);
    }

    fn load_notes(&mut self) {
        let Some(path) = &self.notes_path else {
            return;
        };
        let (notes, seen) = read_notes(path, self.notes_seen);
        self.notes_seen = seen;
        self.pending.extend(notes);
    }

    /// Hands over the notes sent at or before byte `limit` of the output.
    fn flush_notes(&mut self, limit: u64, each: &mut impl FnMut(LogEvent)) {
        while self
            .pending
            .front()
            .is_some_and(|note| note.offset <= limit)
        {
            let Some(note) = self.pending.pop_front() else {
                return;
            };
            let mut event = LogEvent::new(LogKind::UserNote, note.ts.as_deref());
            event.text = Some(note.text);
            event.note_id = note.note_id;
            event.note_way = note.way;
            each(self.normalizer.number(event));
        }
    }

    fn feed(&mut self, piece: &[u8], each: &mut impl FnMut(LogEvent)) {
        let start = self.line_start;
        self.feed_line(piece, start, each);
        self.fed += piece.len() as u64;
        if piece.ends_with(b"\n") {
            self.line_start = self.fed;
        }
    }

    fn feed_line(&mut self, piece: &[u8], start: u64, each: &mut impl FnMut(LogEvent)) {
        let complete = piece.ends_with(b"\n");
        let body = piece.strip_suffix(b"\n").unwrap_or(piece);
        if self.skipping {
            if complete {
                self.skipping = false;
                self.flush_notes(start, each);
                self.note_skipped(each);
            }
            return;
        }
        if self.partial.len() + body.len() > LINE_LIMIT {
            self.partial.clear();
            if complete {
                self.flush_notes(start, each);
                self.note_skipped(each);
            } else {
                self.skipping = true;
            }
            return;
        }
        self.partial.extend_from_slice(body);
        if complete {
            let line = std::mem::take(&mut self.partial);
            self.flush_notes(start, each);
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
        note.detail = Some(
            self.lang
                .pick(
                    "A line over 1 MB was skipped.",
                    "1 MB を超える行を読み飛ばしました。",
                )
                .to_owned(),
        );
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
        assert_eq!(
            events[0].detail.as_deref(),
            Some("A line over 1 MB was skipped.")
        );
        assert!(events.len() > 1);
        let small = LogTail::new(path.clone(), LogProvider::Claude)
            .with_chunk(7)
            .poll()
            .unwrap();
        assert_eq!(events, small);
        let japanese = LogTail::new(path, LogProvider::Claude)
            .with_lang(Lang::Ja)
            .poll()
            .unwrap();
        assert_eq!(
            japanese[0].detail.as_deref(),
            Some("1 MB を超える行を読み飛ばしました。")
        );
    }

    #[test]
    fn notes_are_placed_where_they_were_sent_whatever_the_read_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("attempt-1.jsonl");
        let notes = dir.path().join("attempt-1.notes.jsonl");
        std::fs::write(&path, SESSION).unwrap();
        // One note after the first three lines, one at the very end, one beyond the file.
        let after_three: usize = SESSION.lines().take(3).map(|l| l.len() + 1).sum();
        let offsets = [
            after_three as u64,
            SESSION.len() as u64,
            SESSION.len() as u64 + 500,
        ];
        let text: String = offsets
            .iter()
            .enumerate()
            .map(|(i, offset)| format!("{{\"offset\":{offset},\"text\":\"note {i}\"}}\n"))
            .collect();
        std::fs::write(&notes, text).unwrap();
        let read = |chunk: usize| {
            let mut tail = LogTail::new(path.clone(), LogProvider::Claude)
                .with_notes(notes.clone())
                .with_chunk(chunk);
            let mut events = tail.poll().unwrap();
            assert_eq!(tail.poll().unwrap().len(), 0, "nothing repeats");
            tail.finish(|event| events.push(event));
            events
        };
        let whole = read(4096);
        assert_eq!(whole, read(1));
        let at: Vec<(usize, String)> = whole
            .iter()
            .enumerate()
            .filter(|(_, e)| e.kind == LogKind::UserNote)
            .map(|(i, e)| (i, e.text.clone().unwrap()))
            .collect();
        assert_eq!(at.len(), 3);
        assert_eq!(at[0].1, "note 0");
        let first_three: usize = SESSION
            .lines()
            .take(3)
            .map(|l| Normalizer::new().push_line(l).len())
            .sum();
        assert_eq!(at[0].0, first_three);
        // The other two come after every output line.
        let output_events = whole.len() - 3;
        assert_eq!(at[1].0, output_events + 1);
        assert_eq!(at[2].0, output_events + 2);
        let seqs: Vec<u64> = whole.iter().map(|e| e.seq).collect();
        assert_eq!(seqs, (0..whole.len() as u64).collect::<Vec<_>>());
    }

    #[test]
    fn a_note_keeps_its_id_and_an_old_line_has_none() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("attempt-1.jsonl");
        let notes = dir.path().join("attempt-1.notes.jsonl");
        std::fs::write(&path, "").unwrap();
        std::fs::write(
            &notes,
            "{\"offset\":0,\"text\":\"old\"}\n{\"offset\":0,\"text\":\"new\",\"noteId\":\"N-7\"}\n",
        )
        .unwrap();
        let mut tail = LogTail::new(path, LogProvider::Claude).with_notes(notes);
        let mut events = tail.poll().unwrap();
        tail.finish(|event| events.push(event));
        let ids: Vec<Option<&str>> = events.iter().map(|e| e.note_id.as_deref()).collect();
        assert_eq!(ids, vec![None, Some("N-7")]);
        let json = serde_json::to_string(&events[1]).unwrap();
        assert!(json.contains("\"noteId\":\"N-7\""));
        assert!(
            !serde_json::to_string(&events[0])
                .unwrap()
                .contains("noteId")
        );
    }
}
