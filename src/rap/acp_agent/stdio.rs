//! The agent's stdin and stdout as the line transport of the connection. The crate has one
//! (`Stdio`), behind a feature that pulls in more dependencies; this is the same thing in a
//! few lines: a thread reads stdin and a sink writes stdout, one JSON-RPC message per line.

use std::io::{BufRead, Write};
use std::pin::Pin;

use agent_client_protocol::Lines;
use futures_util::sink::unfold;
use tokio::sync::mpsc::unbounded_channel;
use tokio_stream::wrappers::UnboundedReceiverStream;

type Sink = Pin<Box<dyn futures_util::Sink<String, Error = std::io::Error> + Send>>;

/// The transport of this process's stdin and stdout.
pub fn stdio() -> Lines<Sink, UnboundedReceiverStream<std::io::Result<String>>> {
    let (tx, rx) = unbounded_channel();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            if tx.send(line).is_err() {
                return;
            }
        }
        // Dropping the sender ends the stream: the client has closed its end.
    });
    let sink: Sink = Box::pin(unfold(std::io::stdout(), |out, line: String| async move {
        let mut out_lock = out.lock();
        writeln!(out_lock, "{line}")?;
        out_lock.flush()?;
        drop(out_lock);
        Ok(out)
    }));
    Lines::new(sink, UnboundedReceiverStream::new(rx))
}
