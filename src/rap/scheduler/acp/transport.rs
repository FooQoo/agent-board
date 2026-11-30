//! The stdio of an ACP child, as the line transport the client connects over. The board owns
//! both ends: the child's stdout is read here (not followed from a file) and every JSON-RPC
//! line, in both directions, is also appended to the attempt's `.jsonl` so the run log and
//! a later look at the run have the raw conversation. The first line of that file names the
//! format (`LOG_MARKER`), so a reader can tell it from a native Claude or Codex log.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::pin::Pin;
use std::process::ChildStdout;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use agent_client_protocol::Lines;
use futures_util::sink::unfold;
use tokio::sync::mpsc::unbounded_channel;
use tokio::sync::oneshot;
use tokio_stream::wrappers::UnboundedReceiverStream;

use crate::rap::scheduler::live::LiveInput;

pub(crate) use crate::rap::runlog::{ACP_LOG_MARKER as LOG_MARKER, is_acp_marker as is_marker};

#[derive(Clone)]
struct Log(Arc<Mutex<File>>);

impl Log {
    fn line(&self, line: &str) {
        let mut file = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let _ = writeln!(file, "{line}");
    }
}

/// The transport and a signal that resolves when the child's stdout has ended.
pub(super) type Transport = (
    Lines<
        Pin<Box<dyn futures_util::Sink<String, Error = std::io::Error> + Send>>,
        UnboundedReceiverStream<std::io::Result<String>>,
    >,
    oneshot::Receiver<()>,
    // How many lines have been written to the child so far.
    Arc<AtomicUsize>,
);

/// Connect the child's stdin (through `input`) and stdout to a line transport, logging every
/// line to the file at `log_path`.
pub(super) fn lines(
    input: Arc<LiveInput>,
    stdout: ChildStdout,
    log_path: &Path,
) -> std::io::Result<Transport> {
    let log = Log(Arc::new(Mutex::new(
        OpenOptions::new()
            .append(true)
            .create(true)
            .open(log_path)?,
    )));
    log.line(LOG_MARKER);

    let (incoming_tx, incoming_rx) = unbounded_channel();
    let reader_log = log.clone();
    let (ended, ended_signal) = oneshot::channel();
    std::thread::spawn(move || {
        // Dropped when the loop ends, which is what tells the client the child is gone.
        let _ended = ended;
        let mut reader = BufReader::new(stdout);
        let mut raw = Vec::new();
        loop {
            raw.clear();
            match reader.read_until(b'\n', &mut raw) {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            let line = String::from_utf8_lossy(&raw).trim_end().to_owned();
            if line.is_empty() {
                continue;
            }
            reader_log.line(&line);
            if incoming_tx.send(Ok(line)).is_err() {
                return;
            }
        }
    });

    let written = Arc::new(AtomicUsize::new(0));
    let counter = written.clone();
    let outgoing: Pin<Box<dyn futures_util::Sink<String, Error = std::io::Error> + Send>> =
        Box::pin(unfold((input, log), move |(input, log), line: String| {
            let counter = counter.clone();
            async move {
                log.line(&line);
                input.write_line(&line).map_err(|_| {
                    std::io::Error::new(
                        std::io::ErrorKind::BrokenPipe,
                        "the session input is closed",
                    )
                })?;
                counter.fetch_add(1, Ordering::SeqCst);
                Ok((input, log))
            }
        }));
    Ok((
        Lines::new(outgoing, UnboundedReceiverStream::new(incoming_rx)),
        ended_signal,
        written,
    ))
}

/// Append a line of our own to the attempt's log: a warning, or the reason the client ended
/// the session (`level` is `warning` or `error`). The run log shows it as a status line.
pub(super) fn notice(log: &Path, level: &str, text: &str) {
    let line = serde_json::json!({"rap": "notice", "level": level, "text": text});
    if let Ok(mut file) = OpenOptions::new().append(true).create(true).open(log) {
        let _ = writeln!(file, "{line}");
    }
}
