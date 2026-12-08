//! What the run log routes share: reading the attempts of one run as one numbered sequence,
//! keeping only the newest events, and sending server-sent events.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::path::PathBuf;

use axum::response::sse::Event;
use tokio::sync::mpsc::Sender;

use crate::foundation::lang::Lang;
use crate::system::execution::output_path;
use crate::system::run_log::source::LogAttempt;
use crate::system::run_log::{LogEvent, LogKind, LogProvider, LogStatus, LogTail, notes_path};
use crate::system::store::RuntimeStore;

/// The newest events a snapshot carries; older ones are counted in `omittedBefore`.
pub(super) const SNAPSHOT_LIMIT: usize = 300;

pub(super) type Out = Sender<Result<Event, Infallible>>;

/// Reads the attempts of one run in order and numbers their events as one sequence.
pub(super) struct Follower {
    pub(super) dir: PathBuf,
    pub(super) index: usize,
    pub(super) next_seq: u64,
    pub(super) tail: Option<LogTail>,
    /// The language of the lines the board adds to what it reads.
    pub(super) lang: Lang,
}

impl Follower {
    pub(super) fn new(dir: PathBuf, next_seq: u64) -> Self {
        Self {
            dir,
            index: 0,
            next_seq,
            tail: None,
            lang: Lang::En,
        }
    }

    /// Writes the lines the board adds in `lang`, the board's language.
    pub(super) fn with_lang(mut self, lang: Lang) -> Self {
        self.lang = lang;
        self
    }

    fn provider(attempt: &LogAttempt) -> LogProvider {
        if attempt.provider == "codex" {
            LogProvider::Codex
        } else {
            LogProvider::Claude
        }
    }

    /// Hands over every event the files gained. With `last`, the run is over, so an unfinished
    /// last line counts as a line.
    pub(super) fn advance(
        &mut self,
        attempts: &[LogAttempt],
        last: bool,
        each: &mut impl FnMut(LogEvent),
    ) {
        while let Some(attempt) = attempts.get(self.index) {
            let tail = self.tail.get_or_insert_with(|| {
                LogTail::starting_at(
                    output_path(&self.dir, attempt.attempt_id),
                    Self::provider(attempt),
                    self.next_seq,
                )
                .with_notes(notes_path(&self.dir, attempt.attempt_id))
                .with_lang(self.lang)
            });
            let _ = tail.poll_each(&mut *each);
            let more = self.index + 1 < attempts.len();
            if more || last {
                tail.finish(&mut *each);
            }
            self.next_seq = tail.next_seq();
            if !more {
                return;
            }
            self.index += 1;
            self.tail = None;
        }
    }
}

/// The newest `keep` events pushed into it, and how many older ones fell out.
pub(super) struct Ring {
    keep: usize,
    pub(super) events: VecDeque<LogEvent>,
    pub(super) omitted: usize,
}

impl Ring {
    pub(super) fn new(keep: usize) -> Self {
        Self {
            keep,
            events: VecDeque::new(),
            omitted: 0,
        }
    }

    pub(super) fn push(&mut self, event: LogEvent) {
        if self.events.len() == self.keep {
            self.events.pop_front();
            self.omitted += 1;
        }
        self.events.push_back(event);
    }
}

const KEEP_ALIVE: std::time::Duration = std::time::Duration::from_secs(15);

/// The response that streams the events `rx` receives, with a keep-alive every 15 seconds.
pub(super) fn stream(
    rx: tokio::sync::mpsc::Receiver<Result<Event, Infallible>>,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    use axum::response::sse::{KeepAlive, Sse};
    Sse::new(tokio_stream::wrappers::ReceiverStream::new(rx))
        .keep_alive(KeepAlive::new().interval(KEEP_ALIVE))
        .into_response()
}

pub(super) fn send(tx: &Out, name: &str, id: Option<u64>, data: &serde_json::Value) -> bool {
    let mut event = Event::default().event(name).data(data.to_string());
    if let Some(id) = id {
        event = event.id(id.to_string());
    }
    tx.blocking_send(Ok(event)).is_ok()
}

/// The first event of a card's log when its worktree was seeded or set up: a status row whose
/// detail is the end of the output, an error when the setup command did not succeed. The
/// heading is in `lang`; the output keeps its own text.
pub(super) fn setup_event(
    store: &RuntimeStore,
    project: &str,
    task: i64,
    lang: Lang,
) -> Option<LogEvent> {
    let row = store.worktree_of(project, task).ok().flatten()?;
    if row.setup_log.trim().is_empty() {
        return None;
    }
    let mut event = LogEvent::new(LogKind::Status, None);
    event.status = Some(if row.setup_exit.is_some_and(|code| code != 0) {
        LogStatus::Error
    } else {
        LogStatus::Started
    });
    let heading = lang.pick("Worktree setup", "worktree の準備");
    event.detail = Some(format!("{heading}\n{}", row.setup_log.trim()));
    Some(event)
}
