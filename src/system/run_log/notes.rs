//! The notes a person sent to a live session, kept beside its output file.
//!
//! The provider owns `attempt-N.jsonl`, and its child writes there at its own offset, so the
//! board never appends to it. A note delivered to the session is written as one line of
//! `attempt-N.notes.jsonl` instead, with the size of the output file at that moment. The log
//! reads the two files together and puts each note where it was sent: after every output line
//! that was complete by then. A note is written once, when it is delivered, so reading the log
//! again never repeats it.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::business::decisions::record::DeliveryWay;

/// The most of a notes file that is read; notes are short and few.
const READ_LIMIT: u64 = 4 * 1024 * 1024;

/// One delivered note.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunNote {
    /// The size of the output file when the note was delivered.
    pub offset: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts: Option<String>,
    pub text: String,
    /// The id of the note in the card's note list; lines written before it existed have none.
    #[serde(default, rename = "noteId", skip_serializing_if = "Option::is_none")]
    pub note_id: Option<String>,
    /// How the note reached the agent; lines written before it was kept have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<DeliveryWay>,
}

/// A note to record: when it was delivered, its text, its id in the note list when it has one,
/// and how it reached the agent.
#[derive(Clone, Copy, Debug)]
pub struct NoteEntry<'a> {
    pub ts: &'a str,
    pub text: &'a str,
    pub note_id: Option<&'a str>,
    pub way: DeliveryWay,
}

/// The file that holds the notes delivered to the session of one attempt.
pub fn notes_path(log_dir: &Path, attempt_id: i64) -> PathBuf {
    log_dir.join(format!("attempt-{attempt_id}.notes.jsonl"))
}

/// Records a note delivered to the attempt's session. `output` is the attempt's output file,
/// whose size now is where the note belongs.
pub fn record_note(
    log_dir: &Path,
    attempt_id: i64,
    output: &Path,
    entry: &NoteEntry<'_>,
) -> io::Result<()> {
    let offset = fs::metadata(output).map(|meta| meta.len()).unwrap_or(0);
    let note = RunNote {
        offset,
        ts: Some(entry.ts.to_owned()),
        text: entry.text.to_owned(),
        note_id: entry.note_id.map(str::to_owned),
        way: Some(entry.way),
    };
    let mut line = serde_json::to_string(&note).map_err(io::Error::other)?;
    line.push('\n');
    fs::create_dir_all(log_dir)?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(notes_path(log_dir, attempt_id))?;
    // One write, so a reader never sees half of a note.
    file.write_all(line.as_bytes())
}

/// The complete lines of a notes file after the first `skip` ones; a missing file has none.
/// Returns the notes and how many lines were passed in all.
pub(super) fn read_notes(path: &Path, skip: usize) -> (Vec<RunNote>, usize) {
    let Ok(file) = fs::File::open(path) else {
        return (Vec::new(), skip);
    };
    let mut text = String::new();
    if file.take(READ_LIMIT).read_to_string(&mut text).is_err() {
        return (Vec::new(), skip);
    }
    let complete = match text.rfind('\n') {
        Some(end) => &text[..end],
        None => return (Vec::new(), skip),
    };
    let lines: Vec<&str> = complete.split('\n').collect();
    let notes = lines
        .iter()
        .skip(skip)
        .filter_map(|line| serde_json::from_str::<RunNote>(line).ok())
        .collect();
    (notes, lines.len().max(skip))
}
