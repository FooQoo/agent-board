//! An opt-in tee of the traffic between the board and a live provider child. With
//! `AGBOARD_RECORD_PROVIDER_IO=<dir>` set, every line the board writes to the child's stdin and
//! every line it reads back from the child's output is appended to a JSONL file as
//! `{"dir":"in"|"out","line":"..."}`, in the order the board handled them, after redaction
//! (see `redact`). The files are replayable fixtures of the real provider protocols.
//!
//! Without the variable nothing is recorded and a tee costs one cached lookup. The recording
//! is meant for the fixture harness (`record_harness.rs`); an operator can also set the
//! variable on a server, which then writes `<dir>/session-<millis>.jsonl` for the first live
//! launch and keeps appending to it.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

mod deltas;
mod patterns;
mod redact;
mod scrub;

pub(super) use redact::Redactions;
use redact::Redactor;

/// Where recordings go, when the variable is set.
fn dir() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        std::env::var_os(crate::env_name!("RECORD_PROVIDER_IO"))
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    })
    .as_deref()
}

struct Sink {
    file: File,
    redactor: Redactor,
}

impl Sink {
    fn write(&mut self, lines: Vec<(&'static str, String)>) {
        for (direction, line) in lines {
            let record = serde_json::json!({"dir": direction, "line": line});
            let _ = writeln!(self.file, "{record}");
        }
    }
}

impl Drop for Sink {
    /// Write the pieces of streamed text still held back, so ending a recording loses none.
    fn drop(&mut self) {
        let held = self.redactor.finish();
        self.write(held);
    }
}

static SINK: Mutex<Option<Sink>> = Mutex::new(None);

/// Start recording into `<dir>/<name>.jsonl`, replacing the recording in progress. Does
/// nothing when recording is off.
#[cfg(test)]
pub(super) fn begin(name: &str, redactions: Redactions) {
    let Some(dir) = dir() else { return };
    let _ = std::fs::create_dir_all(dir);
    if let Ok(file) = File::create(dir.join(format!("{name}.jsonl"))) {
        *lock() = Some(Sink {
            file,
            redactor: Redactor::new(redactions),
        });
    }
}

/// Stop recording.
#[cfg(test)]
pub(super) fn end() {
    *lock() = None;
}

fn lock() -> std::sync::MutexGuard<'static, Option<Sink>> {
    SINK.lock().unwrap_or_else(|e| e.into_inner())
}

/// A line the board wrote to the child.
pub(super) fn tee_in(line: &str) {
    tee("in", line);
}

/// A line the board read from the child.
pub(super) fn tee_out(line: &str) {
    tee("out", line);
}

fn tee(direction: &'static str, line: &str) {
    let Some(dir) = dir() else { return };
    let mut sink = lock();
    if sink.is_none() {
        let name = format!("session-{}", super::live::now_millis());
        let Ok(file) = File::create(dir.join(format!("{name}.jsonl"))) else {
            return;
        };
        *sink = Some(Sink {
            file,
            redactor: Redactor::new(Redactions::from_environment()),
        });
    }
    if let Some(sink) = sink.as_mut() {
        let ready = sink.redactor.push(direction, line);
        sink.write(ready);
    }
}

/// `text` with the secrets a recording hides replaced by `<REDACTED>`: the connection secret of
/// this process and the access tokens and bearer credentials the patterns find. Paths, names,
/// timestamps, and ids stay, since the reader is an agent that needs them.
pub fn hide_secrets(text: &str) -> String {
    let mut text = text.to_owned();
    if let Ok(secret) = std::env::var(crate::file_store::session_secret::SECRET_ENV)
        && secret.len() >= 8
    {
        text = text.replace(secret.as_str(), "<REDACTED>");
    }
    patterns::rewrite(&text, patterns::token)
}

#[cfg(test)]
mod tests;
