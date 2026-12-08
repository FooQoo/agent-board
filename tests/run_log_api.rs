//! `GET /api/projects/{project}/tasks/{id}/run/log`: a card's run log as server-sent events,
//! read from fixture output files under a temporary data area.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::mpsc;

use board_core::business::store::FileStore;
use board_core::business::store::watch::WatchMode;
use board_core::domain::{Actor, Assignee, NewTask, ProjectId};
use board_core::server::{self, ServeConfig};
use board_core::system::run_log::{LogEvent, LogProvider, LogTail};
use chrono::{TimeZone, Utc};
use rusqlite::Connection;
use serde_json::Value;
use tokio::sync::oneshot;

const CLAUDE: &str = include_str!("fixtures/runlog/claude-session.jsonl");
const CODEX: &str = include_str!("fixtures/runlog/codex-session.jsonl");

struct Board {
    home: tempfile::TempDir,
    base: String,
    project: ProjectId,
    task: i64,
    stop: Option<oneshot::Sender<()>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Board {
    fn start() -> Board {
        let home = tempfile::tempdir().unwrap();
        let now = Utc.with_ymd_and_hms(2026, 11, 30, 9, 0, 0).unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", now).unwrap().id;
        let task = store
            .create_task(
                &project,
                NewTask {
                    title: "Card".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\ndo it".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                now,
            )
            .unwrap()
            .id;
        let (ready_tx, ready_rx) = mpsc::channel();
        let (stop_tx, stop_rx) = oneshot::channel::<()>();
        let dir = home.path().to_path_buf();
        let handle = std::thread::spawn(move || {
            server::run_until_in(
                &dir,
                WatchMode::Poll,
                ServeConfig { port: 0 },
                async move {
                    let _ = stop_rx.await;
                },
                move |addr| {
                    let _ = ready_tx.send(format!("http://127.0.0.1:{}", addr.port()));
                },
            )
            .unwrap();
        });
        let base = ready_rx.recv().unwrap();
        std::fs::create_dir_all(home.path().join("agboard-logs")).unwrap();
        Board {
            home,
            base,
            project,
            task,
            stop: Some(stop_tx),
            handle: Some(handle),
        }
    }

    fn db(&self) -> Connection {
        Connection::open(self.home.path().join("agboard.db")).unwrap()
    }

    /// A run of the card with one attempt per provider name; returns the work id and the
    /// output file of each attempt. `live` runs are queued, the others are done.
    fn run(&self, providers: &[&str], live: bool) -> (i64, Vec<PathBuf>) {
        let db = self.db();
        let (lane, phase) = if live {
            ("doing", "ready")
        } else {
            ("done", "completed")
        };
        db.execute(
            "INSERT INTO work_items (project_id, workspace, kind, title, rank, lane, phase)
             VALUES (?1, '/ws', 'task', 'Card', 1, ?2, ?3)",
            rusqlite::params![self.project.as_str(), lane, phase],
        )
        .unwrap();
        let work = db.last_insert_rowid();
        db.execute(
            "INSERT INTO board_runs (work_id, project_id, task_id) VALUES (?1, ?2, ?3)",
            rusqlite::params![work, self.project.as_str(), self.task],
        )
        .unwrap();
        let mut files = Vec::new();
        for (epoch, provider) in providers.iter().enumerate() {
            db.execute(
                "INSERT INTO sessions (work_id, phase, provider) VALUES (?1, 'execution', ?2)",
                rusqlite::params![work, provider],
            )
            .unwrap();
            let session = db.last_insert_rowid();
            let attempt: i64 = db
                .query_row(
                    "INSERT INTO attempts (session_id, epoch, state, owner_token)
                     VALUES (?1, ?2, 'running', 'tok') RETURNING id",
                    rusqlite::params![session, epoch as i64 + 1],
                    |row| row.get(0),
                )
                .unwrap();
            files.push(
                self.home
                    .path()
                    .join("agboard-logs")
                    .join(format!("attempt-{attempt}.jsonl")),
            );
        }
        (work, files)
    }

    fn finish(&self, work: i64) {
        let db = self.db();
        db.execute(
            "UPDATE work_items SET lane = 'done', phase = 'completed' WHERE id = ?1",
            [work],
        )
        .unwrap();
        db.execute(
            "UPDATE board_runs SET ended_at = 1234, exit_code = 0 WHERE work_id = ?1",
            [work],
        )
        .unwrap();
    }

    fn url(&self, query: &str) -> String {
        self.url_of(self.task, query)
    }

    fn url_of(&self, task: i64, query: &str) -> String {
        format!(
            "{}/api/projects/{}/tasks/{task}/run/log{query}",
            self.base, self.project
        )
    }

    fn open(&self, query: &str, last_event_id: Option<&str>) -> Stream {
        let mut request = ureq::get(&self.url(query));
        if let Some(id) = last_event_id {
            request = request.header("Last-Event-ID", id);
        }
        let response = request.call().unwrap();
        assert_eq!(
            response.headers().get("content-type").unwrap(),
            "text/event-stream"
        );
        Stream(BufReader::new(Box::new(response.into_body().into_reader())))
    }

    fn status(&self, url: &str) -> u16 {
        ureq::get(url)
            .config()
            .http_status_as_error(false)
            .build()
            .call()
            .unwrap()
            .status()
            .as_u16()
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

struct Stream(BufReader<Box<dyn std::io::Read + Send + Sync>>);

struct Frame {
    name: String,
    id: Option<String>,
    data: Value,
}

impl Stream {
    /// The next event that is not a comment, or `None` when the stream is closed.
    fn next(&mut self) -> Option<Frame> {
        let (mut name, mut id, mut data) = (String::new(), None, String::new());
        loop {
            let mut line = String::new();
            if self.0.read_line(&mut line).unwrap() == 0 {
                return None;
            }
            let line = line.trim_end();
            if line.is_empty() {
                if name.is_empty() {
                    continue;
                }
                return Some(Frame {
                    name,
                    id,
                    data: serde_json::from_str(&data).unwrap(),
                });
            }
            if let Some(value) = line.strip_prefix("event:") {
                name = value.trim().to_owned();
            } else if let Some(value) = line.strip_prefix("id:") {
                id = Some(value.trim().to_owned());
            } else if let Some(value) = line.strip_prefix("data:") {
                data.push_str(value.trim());
            }
        }
    }

    fn expect(&mut self, name: &str) -> Frame {
        let frame = self.next().expect("the stream ended early");
        assert_eq!(frame.name, name, "{:?}", frame.data);
        frame
    }
}

/// The query that reads one run, numbered from 0, the way a single run is addressed.
fn one(work: i64) -> String {
    format!("?workId={work}")
}

fn expected(text: &str, provider: LogProvider) -> Vec<LogEvent> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.jsonl");
    std::fs::write(&path, text).unwrap();
    LogTail::new(path, provider).poll().unwrap()
}

fn seqs(events: &Value) -> Vec<u64> {
    events
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["seq"].as_u64().unwrap())
        .collect()
}

fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

fn append(path: &PathBuf, text: &str) {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

#[test]
fn a_live_run_sends_a_snapshot_then_each_new_event_then_end() {
    let board = Board::start();
    let (work, files) = board.run(&["claude_code"], true);
    let all = expected(CLAUDE, LogProvider::Claude);
    let rows = lines(CLAUDE);
    let first: String = rows[..6].iter().map(|l| format!("{l}\n")).collect();
    let head = expected(&first, LogProvider::Claude);
    assert!(
        head.len() < all.len(),
        "the fixture must grow after the cut"
    );
    // The seventh line is half written when the stream opens.
    let half = &rows[6][..rows[6].len() / 2];
    std::fs::write(&files[0], format!("{first}{half}")).unwrap();

    let mut stream = board.open(&one(work), None);
    let snapshot = stream.expect("snapshot");
    assert_eq!(snapshot.id, None);
    assert_eq!(snapshot.data["workId"], work);
    assert_eq!(snapshot.data["live"], true);
    assert_eq!(snapshot.data["nextSeq"], head.len());
    assert!(snapshot.data.get("omittedBefore").is_none());
    assert_eq!(
        seqs(&snapshot.data["events"]),
        head.iter().map(|e| e.seq).collect::<Vec<_>>()
    );

    // The rest of the file arrives, including the line that was half written.
    append(&files[0], &rows[6][rows[6].len() / 2..]);
    append(&files[0], "\n");
    let rest: String = rows[7..].iter().map(|l| format!("{l}\n")).collect();
    append(&files[0], &rest);
    for event in &all[head.len()..] {
        let frame = stream.expect("event");
        assert_eq!(frame.id.as_deref(), Some(event.seq.to_string().as_str()));
        assert_eq!(frame.data, serde_json::to_value(event).unwrap());
    }
    board.finish(work);
    let end = stream.expect("end");
    assert_eq!(end.data["exitCode"], 0);
    assert_eq!(end.data["endedAt"], 1234);
    assert!(stream.next().is_none(), "the stream closes after end");
}

#[test]
fn a_finished_run_sends_the_snapshot_and_ends_at_once() {
    let board = Board::start();
    let (work, files) = board.run(&["claude_code"], false);
    // The last line has no newline, and the run is over, so it still counts.
    std::fs::write(&files[0], CLAUDE.trim_end()).unwrap();
    board.finish(work);
    let all = expected(CLAUDE, LogProvider::Claude);
    let mut stream = board.open(&one(work), None);
    let snapshot = stream.expect("snapshot");
    assert_eq!(snapshot.data["live"], false);
    assert_eq!(snapshot.data["nextSeq"], all.len());
    assert_eq!(seqs(&snapshot.data["events"]).len(), all.len());
    stream.expect("end");
    assert!(stream.next().is_none());
}

#[test]
fn after_and_last_event_id_return_only_newer_events() {
    let board = Board::start();
    let (work, files) = board.run(&["claude_code"], false);
    std::fs::write(&files[0], CLAUDE).unwrap();
    board.finish(work);
    let total = expected(CLAUDE, LogProvider::Claude).len() as u64;
    assert!(total > 3);

    let mut stream = board.open(&format!("{}&after=2", one(work)), None);
    let snapshot = stream.expect("snapshot");
    assert_eq!(
        seqs(&snapshot.data["events"]),
        (3..total).collect::<Vec<_>>()
    );
    assert_eq!(snapshot.data["nextSeq"], total);

    let mut stream = board.open(&one(work), Some("2"));
    let snapshot = stream.expect("snapshot");
    assert_eq!(
        seqs(&snapshot.data["events"]),
        (3..total).collect::<Vec<_>>()
    );

    let mut stream = board.open(&format!("{}&after={}", one(work), total - 1), None);
    let snapshot = stream.expect("snapshot");
    assert!(snapshot.data["events"].as_array().unwrap().is_empty());
    stream.expect("end");
}

#[test]
fn a_live_run_without_a_file_yet_waits_for_it() {
    let board = Board::start();
    let (work, files) = board.run(&["codex"], true);
    let mut stream = board.open(&one(work), None);
    let snapshot = stream.expect("snapshot");
    assert!(snapshot.data["events"].as_array().unwrap().is_empty());
    assert_eq!(snapshot.data["nextSeq"], 0);
    assert_eq!(snapshot.data["live"], true);

    std::fs::write(&files[0], CODEX).unwrap();
    let all = expected(CODEX, LogProvider::Codex);
    assert!(!all.is_empty());
    for event in &all {
        let frame = stream.expect("event");
        assert_eq!(frame.data, serde_json::to_value(event).unwrap());
    }
    board.finish(work);
    stream.expect("end");
}

#[test]
fn the_attempts_of_a_run_form_one_numbered_sequence() {
    let board = Board::start();
    let (work, files) = board.run(&["claude_code", "codex"], false);
    std::fs::write(&files[0], CLAUDE).unwrap();
    std::fs::write(&files[1], CODEX).unwrap();
    board.finish(work);
    let total =
        expected(CLAUDE, LogProvider::Claude).len() + expected(CODEX, LogProvider::Codex).len();
    let mut stream = board.open(&one(work), None);
    let snapshot = stream.expect("snapshot");
    assert_eq!(
        seqs(&snapshot.data["events"]),
        (0..total as u64).collect::<Vec<_>>()
    );
}

#[test]
fn a_snapshot_keeps_the_newest_events_and_counts_the_rest() {
    let board = Board::start();
    let (work, files) = board.run(&["claude_code"], false);
    let per = expected(CLAUDE, LogProvider::Claude).len();
    let copies = 400 / per + 1;
    std::fs::write(&files[0], CLAUDE.repeat(copies)).unwrap();
    board.finish(work);
    let total = per * copies;
    assert!(total > 300);
    let mut stream = board.open(&one(work), None);
    let snapshot = stream.expect("snapshot");
    let got = seqs(&snapshot.data["events"]);
    assert_eq!(got.len(), 300);
    assert_eq!(*got.last().unwrap(), total as u64 - 1);
    assert_eq!(snapshot.data["omittedBefore"], total - 300);
}

#[test]
fn unknown_cards_runs_and_bad_cursors_are_refused() {
    let board = Board::start();
    let (work, _files) = board.run(&["claude_code"], true);
    assert_eq!(board.status(&board.url_of(9999, "")), 404);
    assert_eq!(board.status(&board.url("?workId=424242")), 404);
    assert_eq!(board.status(&board.url("?after=x")), 400);
    let bad = ureq::get(&board.url(""))
        .header("Last-Event-ID", "nope")
        .config()
        .http_status_as_error(false)
        .build()
        .call()
        .unwrap();
    assert_eq!(bad.status().as_u16(), 400);
    // A run of the card can be named; a stranger host is refused like any board route.
    let mut named = board.open(&format!("?workId={work}"), None);
    assert_eq!(named.expect("snapshot").data["workId"], work);
    let foreign = ureq::get(&board.url(""))
        .header("Host", "evil.example")
        .config()
        .http_status_as_error(false)
        .build()
        .call()
        .unwrap();
    assert_eq!(foreign.status().as_u16(), 403);
}

// --- The whole history of a card: every run in one sequence -------------------------------

const SHIFT: u32 = 24;

impl Board {
    /// Stamps a finished run with its start and end, and an outcome.
    fn stamp(&self, work: i64, started: i64, ended: i64, exit: i64) {
        self.db()
            .execute(
                "UPDATE board_runs SET linked_at = ?2, ended_at = ?3, exit_code = ?4
                 WHERE work_id = ?1",
                rusqlite::params![work, started, ended, exit],
            )
            .unwrap();
    }

    /// Gives the run's session the id a later run resumes.
    fn save_session(&self, work: i64, native: &str) {
        self.db()
            .execute(
                "UPDATE sessions SET native_id = ?2 WHERE work_id = ?1",
                rusqlite::params![work, native],
            )
            .unwrap();
    }

    /// A finished run whose single attempt printed `text`; `None` leaves the file out.
    fn done(&self, text: Option<&str>, started: i64, exit: i64) -> i64 {
        let (work, files) = self.run(&["claude_code"], false);
        if let Some(text) = text {
            std::fs::write(&files[0], text).unwrap();
        }
        self.finish(work);
        self.stamp(work, started, started + 60, exit);
        work
    }

    fn snapshot(&self, query: &str) -> Value {
        self.open(query, None).expect("snapshot").data
    }

    fn earlier(&self, before: u64) -> Value {
        let text = ureq::get(&self.url(&format!("?before={before}")))
            .call()
            .unwrap()
            .body_mut()
            .read_to_string()
            .unwrap();
        serde_json::from_str(&text).unwrap()
    }
}

fn base(work: i64) -> u64 {
    (work as u64) << SHIFT
}

fn boundaries(events: &Value) -> Vec<&Value> {
    events
        .as_array()
        .unwrap()
        .iter()
        .filter(|event| event["status"] == "run_boundary")
        .collect()
}

#[test]
fn the_runs_of_a_card_are_one_sequence_with_a_boundary_before_each() {
    let board = Board::start();
    let first = board.done(Some(CLAUDE), 1_800_000_000, 0);
    board.save_session(first, "native-1");
    let second = board.done(Some(CLAUDE), 1_800_001_000, 1);
    let per = expected(CLAUDE, LogProvider::Claude).len() as u64;

    let snapshot = board.snapshot("");
    let events = &snapshot["events"];
    let got = seqs(events);
    let want: Vec<u64> = [first, second]
        .iter()
        .flat_map(|w| (0..=per).map(move |i| base(*w) + i))
        .collect();
    assert_eq!(got, want, "unique, increasing, and the same on every read");
    assert_eq!(snapshot["workId"], second);
    assert_eq!(snapshot["nextSeq"], base(second) + per + 1);
    assert!(snapshot.get("omittedBefore").is_none());
    assert!(snapshot.get("earlierRuns").is_none());

    let marks = boundaries(events);
    assert_eq!(marks.len(), 2);
    let one = &marks[0]["boundary"];
    assert_eq!(one["run"], 1);
    assert_eq!(one["workId"], first);
    assert_eq!(one["resumed"], false);
    assert_eq!(one["exitCode"], 0);
    assert_eq!(one["startedAt"], "2027-01-15T08:00:00Z");
    assert_eq!(one["endedAt"], "2027-01-15T08:01:00Z");
    assert_eq!(marks[0]["seq"], base(first));
    let two = &marks[1]["boundary"];
    assert_eq!(two["run"], 2);
    assert_eq!(two["resumed"], true);
    assert_eq!(two["exitCode"], 1);
    assert_eq!(two["stopped"], false);

    // The events of a run are what a single read of that run says, moved to its range.
    let single = board.snapshot(&one_run(second));
    let moved: Vec<u64> = seqs(&single["events"])
        .iter()
        .map(|s| base(second) + 1 + s)
        .collect();
    assert_eq!(&got[got.len() - per as usize..], moved.as_slice());
}

fn one_run(work: i64) -> String {
    format!("?workId={work}")
}

#[test]
fn a_cursor_resumes_across_the_boundary_of_two_runs() {
    let board = Board::start();
    let first = board.done(Some(CLAUDE), 1_800_000_000, 0);
    let second = board.done(Some(CLAUDE), 1_800_001_000, 0);
    let per = expected(CLAUDE, LogProvider::Claude).len() as u64;
    let last_of_first = base(first) + per;

    // After the last event of the first run, the next thing is the second run's boundary.
    let snapshot = board.snapshot(&format!("?after={last_of_first}"));
    let got = seqs(&snapshot["events"]);
    assert_eq!(got.first(), Some(&base(second)));
    assert_eq!(got.len() as u64, per + 1);
    assert_eq!(snapshot["events"][0]["status"], "run_boundary");

    // A cursor inside the first run carries on through the boundary into the second.
    let mid = base(first) + 3;
    let mut stream = board.open("", Some(&mid.to_string()));
    let snapshot = stream.expect("snapshot").data;
    let got = seqs(&snapshot["events"]);
    assert_eq!(got.first(), Some(&(mid + 1)));
    assert!(got.contains(&base(second)));
    assert_eq!(got.len() as u64, (per - 3) + per + 1);
    stream.expect("end");
}

#[test]
fn only_the_newest_two_runs_are_read_first_and_before_pages_back() {
    let board = Board::start();
    let first = board.done(Some(CLAUDE), 1_800_000_000, 0);
    let second = board.done(Some(CLAUDE), 1_800_001_000, 0);
    let third = board.done(Some(CLAUDE), 1_800_002_000, 0);
    let per = expected(CLAUDE, LogProvider::Claude).len() as u64;

    let snapshot = board.snapshot("");
    let got = seqs(&snapshot["events"]);
    assert_eq!(got.len() as u64, 2 * (per + 1));
    assert_eq!(got.first(), Some(&base(second)));
    assert_eq!(snapshot["earlierRuns"], 1);
    assert!(snapshot.get("omittedBefore").is_none());

    let page = board.earlier(base(second));
    let before = seqs(&page["events"]);
    assert_eq!(before.first(), Some(&base(first)));
    assert_eq!(before.last(), Some(&(base(first) + per)));
    assert!(page.get("earlierRuns").is_none());

    // A number inside a run pages from that run: its own start, then the run before it.
    let page = board.earlier(base(third) + 2);
    let part = seqs(&page["events"]);
    assert_eq!(part.last(), Some(&(base(third) + 1)));
    assert_eq!(part.first(), Some(&base(second)));
    assert_eq!(page["earlierRuns"], 1);
}

#[test]
fn the_snapshot_cap_cuts_the_oldest_runs_first_and_before_returns_the_cut() {
    let board = Board::start();
    let first = board.done(Some(CLAUDE), 1_800_000_000, 0);
    let per = expected(CLAUDE, LogProvider::Claude).len();
    let copies = 400 / per + 1;
    let big = board.done(Some(&CLAUDE.repeat(copies)), 1_800_001_000, 0);
    let total = per * copies;

    let snapshot = board.snapshot("");
    let got = seqs(&snapshot["events"]);
    assert_eq!(got.len(), 300);
    assert!(
        got.iter().all(|seq| *seq >> SHIFT == big as u64),
        "the old run is cut first"
    );
    assert_eq!(*got.last().unwrap(), base(big) + total as u64);
    assert_eq!(snapshot["omittedBefore"], total + 1 - 300);
    assert_eq!(snapshot["earlierRuns"], 1);

    // Paging back returns the events that were cut, then the run before.
    let page = board.earlier(got[0]);
    let back = seqs(&page["events"]);
    assert_eq!(back.len(), total + 1 - 300 + per + 1);
    assert_eq!(back.first(), Some(&base(first)));
    assert_eq!(back.last(), Some(&(got[0] - 1)));
    assert!(page.get("omittedBefore").is_none());
}

#[test]
fn a_run_id_reads_exactly_one_run_numbered_from_zero() {
    let board = Board::start();
    let first = board.done(Some(CLAUDE), 1_800_000_000, 0);
    let _second = board.done(Some(CLAUDE), 1_800_001_000, 0);
    let per = expected(CLAUDE, LogProvider::Claude).len() as u64;
    let snapshot = board.snapshot(&one_run(first));
    assert_eq!(snapshot["workId"], first);
    assert_eq!(seqs(&snapshot["events"]), (0..per).collect::<Vec<_>>());
    assert!(boundaries(&snapshot["events"]).is_empty());
}

#[test]
fn a_run_whose_log_file_is_missing_still_shows_its_boundary() {
    let board = Board::start();
    let lost = board.done(None, 1_800_000_000, 0);
    let kept = board.done(Some(CLAUDE), 1_800_001_000, 0);
    let per = expected(CLAUDE, LogProvider::Claude).len();
    let snapshot = board.snapshot("");
    let got = seqs(&snapshot["events"]);
    assert_eq!(got.len(), 1 + per + 1);
    assert_eq!(got[0], base(lost));
    assert_eq!(got[1], base(kept));
}

#[test]
fn a_card_that_never_ran_has_an_empty_log() {
    let board = Board::start();
    let mut stream = board.open("", None);
    let snapshot = stream.expect("snapshot").data;
    assert!(snapshot["events"].as_array().unwrap().is_empty());
    assert_eq!(snapshot["live"], false);
    stream.expect("end");
}

#[test]
fn notes_and_acp_logs_keep_working_in_every_run() {
    let board = Board::start();
    let acp = [
        board_core::system::run_log::ACP_LOG_MARKER,
        r#"{"jsonrpc":"2.0","id":1,"method":"session/prompt","params":{}}"#,
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"done"}}}}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":{"stopReason":"end_turn"}}"#,
    ]
    .join("\n")
        + "\n";
    let first = board.done(Some(&acp), 1_800_000_000, 0);
    let second = board.done(Some(CLAUDE), 1_800_001_000, 0);
    // A note sent to the second run is read from the file beside its output.
    let attempt: i64 = board
        .db()
        .query_row(
            "SELECT a.id FROM attempts a JOIN sessions s ON s.id = a.session_id
             WHERE s.work_id = ?1",
            [second],
            |row| row.get(0),
        )
        .unwrap();
    let dir = board.home.path().join("agboard-logs");
    let output = dir.join(format!("attempt-{attempt}.jsonl"));
    board_core::system::run_log::record_note(
        &dir,
        attempt,
        &output,
        &board_core::system::run_log::NoteEntry {
            ts: "2027-01-15T08:20:00Z",
            text: "a note",
            note_id: Some("n-1"),
            way: board_core::business::decisions::record::DeliveryWay::Resume,
        },
    )
    .unwrap();

    let snapshot = board.snapshot("");
    let events = snapshot["events"].as_array().unwrap();
    let in_first: Vec<&Value> = events
        .iter()
        .filter(|e| e["seq"].as_u64().unwrap() >> SHIFT == first as u64)
        .collect();
    let kinds: Vec<_> = in_first
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"assistant_text"), "{kinds:?}");
    let notes: Vec<&Value> = events.iter().filter(|e| e["kind"] == "user_note").collect();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["noteId"], "n-1");
    assert_eq!(notes[0]["noteWay"], "resume");
    assert_eq!(notes[0]["seq"].as_u64().unwrap() >> SHIFT, second as u64);
}

#[test]
fn a_live_newest_run_streams_after_the_history() {
    let board = Board::start();
    let first = board.done(Some(CLAUDE), 1_800_000_000, 0);
    let (live, files) = board.run(&["codex"], true);
    let per = expected(CLAUDE, LogProvider::Claude).len() as u64;
    let mut stream = board.open("", None);
    let snapshot = stream.expect("snapshot").data;
    assert_eq!(snapshot["live"], true);
    assert_eq!(snapshot["workId"], live);
    let got = seqs(&snapshot["events"]);
    assert_eq!(got.len() as u64, per + 1 + 1);
    assert_eq!(got[0], base(first));
    assert_eq!(snapshot["nextSeq"], base(live) + 1);
    let boundary = &boundaries(&snapshot["events"])[1]["boundary"];
    assert!(boundary.get("endedAt").is_none());

    std::fs::write(&files[0], CODEX).unwrap();
    let all = expected(CODEX, LogProvider::Codex);
    for event in &all {
        let frame = stream.expect("event");
        let id = (base(live) + 1 + event.seq).to_string();
        assert_eq!(frame.id.as_deref(), Some(id.as_str()));
    }
    board.finish(live);
    stream.expect("end");
}

impl Board {
    /// What the first attempt of a run reported, written the way the ACP client keeps it.
    fn record_usage(&self, work: i64, input: i64, cost: Option<f64>) {
        let db = self.db();
        let attempt: i64 = db
            .query_row(
                "SELECT a.id FROM attempts a JOIN sessions s ON s.id = a.session_id
                 WHERE s.work_id = ?1 ORDER BY a.id LIMIT 1",
                [work],
                |row| row.get(0),
            )
            .unwrap();
        db.execute(
            "INSERT INTO attempt_usage (attempt_id, input_tokens, output_tokens,
                 cache_read_tokens, cache_write_tokens, thought_tokens, cost_amount,
                 cost_currency, updated_at)
             VALUES (?1, ?2, 5, 10, 1, 0, ?3, ?4, 1)",
            rusqlite::params![attempt, input, cost, cost.map(|_| "USD")],
        )
        .unwrap();
    }

    fn get_json(&self, path: &str) -> (u16, Value) {
        let mut response = ureq::get(&format!("{}{path}", self.base))
            .config()
            .http_status_as_error(false)
            .build()
            .call()
            .unwrap();
        let status = response.status().as_u16();
        let text = response.body_mut().read_to_string().unwrap();
        (status, serde_json::from_str(&text).unwrap())
    }
}

#[test]
fn the_boundary_and_the_end_of_a_run_carry_what_the_run_used() {
    let board = Board::start();
    let first = board.done(Some(CLAUDE), 1_800_000_000, 0);
    board.save_session(first, "native-1");
    board.record_usage(first, 100, Some(0.5));
    // The second run reported nothing: its separator has no usage, which is not zero.
    let second = board.done(Some(CLAUDE), 1_800_001_000, 1);

    let snapshot = board.snapshot("");
    let marks = boundaries(&snapshot["events"]);
    let usage = &marks[0]["boundary"]["usage"];
    assert_eq!(usage["tokens"]["input"], 100);
    assert_eq!(usage["tokens"]["total"], 116);
    assert_eq!(usage["costs"][0]["currency"], "USD");
    assert_eq!(usage["recordedAttempts"], 1);
    assert!(marks[1]["boundary"].get("usage").is_none());

    let mut stream = board.open(&one(first), None);
    stream.expect("snapshot");
    let end = stream.expect("end");
    assert_eq!(end.data["usage"]["tokens"]["input"], 100);
    let mut stream = board.open(&one(second), None);
    stream.expect("snapshot");
    assert!(stream.expect("end").data.get("usage").is_none());
}

#[test]
fn the_usage_endpoint_lists_each_run_and_is_null_for_a_run_that_recorded_nothing() {
    let board = Board::start();
    let path = format!("/api/projects/{}/tasks/{}/usage", board.project, board.task);
    let (status, never) = board.get_json(&path);
    assert_eq!(status, 200);
    assert_eq!(never, serde_json::json!({"usage": null, "runs": []}));

    let first = board.done(Some(CLAUDE), 1_800_000_000, 0);
    board.save_session(first, "native-1");
    board.record_usage(first, 100, Some(0.5));
    let second = board.done(Some(CLAUDE), 1_800_001_000, 1);
    let (_, body) = board.get_json(&path);
    assert_eq!(body["usage"]["recordedAttempts"], 1);
    assert_eq!(body["usage"]["unrecordedAttempts"], 1);
    let runs = body["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(
        (runs[0]["run"].clone(), runs[0]["workId"].clone()),
        (1.into(), first.into())
    );
    assert_eq!(runs[0]["startedAt"], "2027-01-15T08:00:00Z");
    assert_eq!(runs[0]["usage"]["tokens"]["output"], 5);
    assert_eq!(runs[1]["run"], 2);
    assert_eq!(runs[1]["workId"], second);
    assert!(runs[1]["usage"].is_null());

    let (status, error) =
        board.get_json(&format!("/api/projects/{}/tasks/99/usage", board.project));
    assert_eq!(status, 404, "{error}");
    let (status, error) =
        board.get_json(&format!("/api/projects/{}/epics/nope/usage", board.project));
    assert_eq!(status, 404, "{error}");
}
