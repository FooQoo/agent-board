//! Lamp on the board server: the status board of the coding agents' chats, kept in memory.
//!
//! - `POST /api/lamp/events` takes one event or a list from `agboard lamp hook` on this PC. It is
//!   a local route, open like `POST /api/notify`: the listener is on 127.0.0.1 only, the Host
//!   guard has already accepted the request, and the body must be declared as JSON, which a web
//!   page elsewhere cannot send across sites without a preflight the board never allows.
//! - `GET /api/lamp/sessions` answers the whole board; `GET /api/lamp/stream` sends it as
//!   server-sent events, once on connecting and again after each change. Both are reads, so the
//!   remote entrance serves them behind its passcode session.
//!
//! The board lives in memory. When the server stops it is saved to `lamp-board.json` in the data
//! area (owner-only), and the next server reads it back if it was saved recently.

mod routes;

use std::convert::Infallible;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::response::sse::{self, KeepAlive, Sse};
use tokio::sync::watch;
use tokio_stream::wrappers::WatchStream;
use tokio_stream::{Stream, StreamExt};

use super::AppState;
use crate::domain::lamp::{Board, Event};
pub(crate) use routes::{local_routes, read_routes};

/// The route of the board's live feed; the remote entrance bounds it like `/api/events`.
pub(crate) const STREAM_PATH: &str = "/api/lamp/stream";
/// The file the board is handed over in.
const HANDOFF_FILE: &str = "lamp-board.json";
/// A saved board older than this is not read back: its chats have moved on.
const HANDOFF_MS: u64 = 10 * 60_000;
/// How often cards without news and quiet subagents are dropped.
const PRUNE_EVERY: Duration = Duration::from_secs(60);
const KEEP_ALIVE: Duration = Duration::from_secs(15);

/// The board and the feed of its rendered snapshots.
pub(crate) struct LampBoard {
    board: Mutex<Board>,
    updates: watch::Sender<String>,
}

impl Default for LampBoard {
    fn default() -> Self {
        Self::new(Board::default())
    }
}

impl LampBoard {
    fn new(board: Board) -> Self {
        let (updates, _) = watch::channel(render(&board, now_ms()));
        Self {
            board: Mutex::new(board),
            updates,
        }
    }

    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Applies the events. Returns whether every one was usable.
    pub(crate) fn apply(&self, events: &[Event]) -> bool {
        let now = now_ms();
        let mut board = self.board();
        let usable = events.iter().filter(|e| board.apply(e, now)).count();
        if usable > 0 {
            self.updates.send_replace(render(&board, now));
        }
        usable == events.len()
    }

    pub(crate) fn prune(&self) {
        let now = now_ms();
        let mut board = self.board();
        if board.prune(now) {
            self.updates.send_replace(render(&board, now));
        }
    }

    /// The whole board as a page receives it: `{"now": …, "sessions": […]}`.
    pub(crate) fn snapshot(&self) -> String {
        render(&self.board(), now_ms())
    }

    /// The board saved by the server this one replaces, if it was saved recently. The file is
    /// removed either way.
    pub(crate) fn load(data_dir: &Path) -> Self {
        let path = handoff_path(data_dir);
        let saved = std::fs::read(&path).ok();
        let _ = std::fs::remove_file(&path);
        let now = now_ms();
        let mut board = saved
            .and_then(|bytes| serde_json::from_slice::<(u64, Board)>(&bytes).ok())
            .filter(|(at, _)| now.saturating_sub(*at) <= HANDOFF_MS)
            .map(|(_, board)| board)
            .unwrap_or_default();
        board.prune(now);
        Self::new(board)
    }

    /// Saves the board for the next server, readable by its owner only. Nothing is saved when
    /// the board is empty.
    pub(crate) fn save(&self, data_dir: &Path) {
        let json = {
            let board = self.board();
            if board.is_empty() {
                return;
            }
            serde_json::to_vec(&(now_ms(), &*board))
        };
        if let Ok(json) = json {
            let _ = write_owner_only(&handoff_path(data_dir), &json);
        }
    }

    /// The live feed of a page: the board now, then the board after each change.
    pub(crate) fn stream<H: Send + Sync + 'static>(
        &self,
        hold: H,
    ) -> Sse<impl Stream<Item = Result<sse::Event, Infallible>> + use<H>> {
        let first = self.snapshot();
        let changes = WatchStream::from_changes(self.updates.subscribe());
        let events = tokio_stream::once(first).chain(changes).map(move |data| {
            let _ = &hold;
            Ok(sse::Event::default().data(data))
        });
        Sse::new(events).keep_alive(KeepAlive::new().interval(KEEP_ALIVE))
    }
}

/// Drops cards without news and quiet subagents now and then, for as long as the server runs.
pub(crate) fn spawn_prune(state: &Arc<AppState>) {
    let state = Arc::downgrade(state);
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(PRUNE_EVERY);
        tick.tick().await;
        loop {
            tick.tick().await;
            let Some(state) = state.upgrade() else {
                return;
            };
            state.lamp.prune();
        }
    });
}

fn render(board: &Board, now: u64) -> String {
    serde_json::to_string(&board.snapshot(now)).unwrap_or_default()
}

fn handoff_path(data_dir: &Path) -> PathBuf {
    data_dir.join(HANDOFF_FILE)
}

/// Writes `bytes` whole under a temporary name with owner-only permissions, then puts it in place.
fn write_owner_only(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    crate::foundation::storage::create_private_dir(dir)?;
    let temp = dir.join(format!(".{HANDOFF_FILE}.{}", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let written = (|| {
        let mut file = crate::foundation::storage::create_new_owner_only(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&temp, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::lamp::State;

    fn working(session: &str) -> Event {
        Event {
            source: "claude-code".into(),
            session: session.into(),
            project: Some("app".into()),
            state: Some(State::Working),
            ..Event::default()
        }
    }

    fn sessions(lamp: &LampBoard) -> usize {
        let shown: serde_json::Value = serde_json::from_str(&lamp.snapshot()).unwrap();
        shown["sessions"].as_array().unwrap().len()
    }

    #[test]
    fn a_stopping_server_hands_the_board_to_the_next_one_privately() {
        let dir = tempfile::tempdir().unwrap();
        let lamp = LampBoard::default();
        assert!(lamp.apply(&[working("a"), working("b")]));
        lamp.save(dir.path());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(handoff_path(dir.path()))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let next = LampBoard::load(dir.path());
        assert_eq!(sessions(&next), 2);
        assert!(!handoff_path(dir.path()).exists());
        // Read once: a third server starts empty.
        assert_eq!(sessions(&LampBoard::load(dir.path())), 0);
    }

    #[test]
    fn an_old_or_broken_handoff_is_not_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let lamp = LampBoard::default();
        lamp.apply(&[working("a")]);
        let old = serde_json::to_vec(&(now_ms() - HANDOFF_MS - 1, &*lamp.board())).unwrap();
        std::fs::write(handoff_path(dir.path()), old).unwrap();
        assert_eq!(sessions(&LampBoard::load(dir.path())), 0);
        std::fs::write(handoff_path(dir.path()), b"{").unwrap();
        assert_eq!(sessions(&LampBoard::load(dir.path())), 0);
    }

    #[test]
    fn an_empty_board_leaves_no_file() {
        let dir = tempfile::tempdir().unwrap();
        LampBoard::default().save(dir.path());
        assert!(!handoff_path(dir.path()).exists());
    }

    #[test]
    fn an_unusable_event_changes_nothing() {
        let lamp = LampBoard::default();
        let mut feed = lamp.updates.subscribe();
        feed.mark_unchanged();
        assert!(!lamp.apply(&[Event::default()]));
        assert!(!feed.has_changed().unwrap());
        assert!(lamp.apply(&[working("a")]));
        assert!(feed.has_changed().unwrap());
    }
}
