//! `GET /api/projects/{project}/tasks/{id}/run/log`: a card's run log as server-sent events,
//! read from fixture output files under a temporary data area.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::mpsc;

use chrono::{TimeZone, Utc};
use remote_agent_project::domain::{Actor, Assignee, NewTask, ProjectId};
use remote_agent_project::file_store::FileStore;
use remote_agent_project::file_store::watch::WatchMode;
use remote_agent_project::rap::runlog::{LogEvent, LogProvider, LogTail};
use remote_agent_project::server::{self, ServeConfig};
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
                    description: "do it".into(),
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
        std::fs::create_dir_all(home.path().join("rap-logs")).unwrap();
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
        Connection::open(self.home.path().join("rap.db")).unwrap()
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
                    .join("rap-logs")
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

    let mut stream = board.open("", None);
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
    let mut stream = board.open("", None);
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

    let mut stream = board.open("?after=2", None);
    let snapshot = stream.expect("snapshot");
    assert_eq!(
        seqs(&snapshot.data["events"]),
        (3..total).collect::<Vec<_>>()
    );
    assert_eq!(snapshot.data["nextSeq"], total);

    let mut stream = board.open("", Some("2"));
    let snapshot = stream.expect("snapshot");
    assert_eq!(
        seqs(&snapshot.data["events"]),
        (3..total).collect::<Vec<_>>()
    );

    let mut stream = board.open(&format!("?after={}", total - 1), None);
    let snapshot = stream.expect("snapshot");
    assert!(snapshot.data["events"].as_array().unwrap().is_empty());
    stream.expect("end");
}

#[test]
fn a_live_run_without_a_file_yet_waits_for_it() {
    let board = Board::start();
    let (work, files) = board.run(&["codex"], true);
    let mut stream = board.open("", None);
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
    let mut stream = board.open("", None);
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
    let copies = 2100 / per + 1;
    std::fs::write(&files[0], CLAUDE.repeat(copies)).unwrap();
    board.finish(work);
    let total = per * copies;
    assert!(total > 2000);
    let mut stream = board.open("", None);
    let snapshot = stream.expect("snapshot");
    let got = seqs(&snapshot.data["events"]);
    assert_eq!(got.len(), 2000);
    assert_eq!(*got.last().unwrap(), total as u64 - 1);
    assert_eq!(snapshot.data["omittedBefore"], total - 2000);
}

#[test]
fn unknown_cards_runs_and_bad_cursors_are_refused() {
    let board = Board::start();
    // A card with no run.
    assert_eq!(board.status(&board.url("")), 404);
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
