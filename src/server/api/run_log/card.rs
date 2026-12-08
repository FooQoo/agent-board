//! The whole log of a card: the events of all its runs, in order, as one numbered sequence.
//!
//! A run's events are numbered from `work id << SEQ_SHIFT`, so a number never changes when
//! another run is added and the cursor of a reconnect stays valid across run boundaries. The
//! first event of a run is its `run_boundary`. Reading is lazy: the newest runs are read
//! first, and older ones only when the snapshot has room or the client asks with `before`.

use chrono::{DateTime, SecondsFormat};

use super::read::{Follower, Out, Ring, SNAPSHOT_LIMIT, send, setup_event};
use crate::system::run_log::{LogEvent, LogKind, LogStatus, RunBoundary};
use crate::system::runs::card_runs::CardRun;
use crate::system::{runs::RunOwner, store::RuntimeStore};

/// Bits of a number kept for the position inside a run; the rest is the run's work id.
const SEQ_SHIFT: u32 = 24;
/// How many runs a snapshot, or one page of earlier runs, reads at most.
const RUNS_PER_PAGE: usize = 2;
const POLL: std::time::Duration = std::time::Duration::from_millis(250);

pub(super) fn base_of(work_id: i64) -> u64 {
    (work_id as u64) << SEQ_SHIFT
}

fn time(seconds: i64) -> Option<String> {
    DateTime::from_timestamp(seconds, 0).map(|at| at.to_rfc3339_opts(SecondsFormat::Secs, true))
}

/// The usage of one run as the log shows it; absent when nothing was recorded or it cannot be read.
pub(super) fn run_usage(store: &RuntimeStore, work_id: i64) -> Option<serde_json::Value> {
    let total = store.work_usage(work_id).ok()?;
    let json = crate::system::runs::usage::view::usage_json(&total);
    (!json.is_null()).then_some(json)
}

fn boundary_event(store: &RuntimeStore, run: &CardRun) -> LogEvent {
    let mut event = LogEvent::new(LogKind::Status, time(run.started_at).as_deref());
    event.seq = base_of(run.work_id);
    event.status = Some(LogStatus::RunBoundary);
    event.boundary = Some(RunBoundary {
        work_id: run.work_id,
        run: run.ordinal,
        started_at: time(run.started_at),
        ended_at: run.ended_at.and_then(time),
        exit_code: run.exit_code,
        resumed: run.resumed,
        stopped: run.stopped,
        usage: run_usage(store, run.work_id),
    });
    event
}

/// Reads one run into `ring`, keeping the events `wanted` takes. Returns the follower, which
/// carries on from where the files ended.
fn read_run(
    ctx: &Ctx,
    run: &CardRun,
    wanted: &dyn Fn(&LogEvent) -> bool,
    ring: &mut Ring,
) -> Follower {
    let base = base_of(run.work_id);
    let boundary = boundary_event(&ctx.store, run);
    if wanted(&boundary) {
        ring.push(boundary);
    }
    let mut next_seq = base + 1;
    // What the project's setup command printed belongs to a card's first run; a request's
    // planning run has none.
    if ctx.is_first_own_run(run)
        && let RunOwner::Card(task) | RunOwner::Epic(task) = &ctx.owner
        && let Some(mut event) = setup_event(&ctx.store, &ctx.project, *task, ctx.lang)
    {
        event.seq = next_seq;
        next_seq += 1;
        if wanted(&event) {
            ring.push(event);
        }
    }
    let mut follower = Follower::new(ctx.dir.clone(), next_seq).with_lang(ctx.lang);
    follower.advance(&run.attempts, !run.live, &mut |event| {
        if wanted(&event) {
            ring.push(event);
        }
    });
    follower
}

pub(super) struct Ctx {
    pub(super) store: RuntimeStore,
    pub(super) project: String,
    pub(super) owner: RunOwner,
    pub(super) dir: std::path::PathBuf,
    /// The board's saved language, which the lines the board adds are written in.
    pub(super) lang: crate::foundation::lang::Lang,
    /// The notes of a card, by request ID: the planning run a note started before the card ran
    /// (see `notes::plan`) shows among the card's runs.
    pub(super) notes: Vec<String>,
}

impl Ctx {
    /// Every run the log shows, in the order they started and numbered from 1: the owner's
    /// own runs and the planning runs of its notes.
    pub(super) fn runs(&self) -> Result<Vec<CardRun>, crate::system::store::RuntimeError> {
        let mut runs = self.store.owner_runs(&self.project, &self.owner)?;
        if self.notes.is_empty() {
            return Ok(runs);
        }
        for note in &self.notes {
            runs.extend(
                self.store
                    .owner_runs(&self.project, &RunOwner::Request(note.clone()))?,
            );
        }
        runs.sort_by_key(|run| run.work_id);
        for (index, run) in runs.iter_mut().enumerate() {
            run.ordinal = u32::try_from(index + 1).unwrap_or(u32::MAX);
        }
        Ok(runs)
    }

    /// Whether `run` is the first run of the owner itself, which the output of the project's
    /// setup command belongs to; a note's planning run never is.
    fn is_first_own_run(&self, run: &CardRun) -> bool {
        if self.notes.is_empty() {
            return run.ordinal == 1;
        }
        self.store
            .owner_runs(&self.project, &self.owner)
            .ok()
            .and_then(|runs| runs.first().map(|first| first.work_id))
            == Some(run.work_id)
    }
}

/// Events of the newest runs before `upto` (all of them without it), oldest first.
pub(super) struct Page {
    pub(super) events: Vec<LogEvent>,
    /// Events dropped from the oldest run read to stay within the limit.
    pub(super) omitted: usize,
    /// Older runs that were not read at all.
    pub(super) earlier_runs: usize,
    /// The follower of the newest run, when that run was read.
    pub(super) follower: Option<Follower>,
}

/// Reads the newest runs among `runs` (oldest first) whose events come before `upto`.
pub(super) fn read_back(ctx: &Ctx, runs: &[CardRun], upto: Option<u64>) -> Page {
    let newest = runs.last().map(|run| run.work_id);
    let wanted = |event: &LogEvent| upto.is_none_or(|upto| event.seq < upto);
    let mut chunks = Vec::new();
    let (mut budget, mut omitted, mut read) = (SNAPSHOT_LIMIT, 0, 0);
    let mut follower = None;
    for run in runs.iter().rev() {
        if budget == 0 || read == RUNS_PER_PAGE {
            break;
        }
        let mut ring = Ring::new(budget);
        let started = read_run(ctx, run, &wanted, &mut ring);
        if Some(run.work_id) == newest {
            follower = Some(started);
        }
        budget -= ring.events.len();
        omitted += ring.omitted;
        read += 1;
        chunks.push(ring.events);
    }
    Page {
        events: chunks.into_iter().rev().flatten().collect(),
        omitted,
        earlier_runs: runs.len() - read,
        follower,
    }
}

/// The runs whose events can come before `upto`.
pub(super) fn runs_before(runs: Vec<CardRun>, upto: u64) -> Vec<CardRun> {
    runs.into_iter()
        .filter(|run| base_of(run.work_id) < upto)
        .collect()
}

fn state_of(ctx: &Ctx, work_id: i64) -> Option<CardRun> {
    let runs = ctx.runs().ok()?;
    runs.into_iter().find(|run| run.work_id == work_id)
}

/// Sends the snapshot of a card's whole log, then follows its newest run while it is live.
pub(super) fn follow_card(ctx: &Ctx, after: Option<u64>, tx: &Out) {
    let Ok(runs) = ctx.runs() else {
        return;
    };
    let Some(last) = runs.last().cloned() else {
        // A card that never ran has an empty log, which the screen shows with its Run button.
        let snapshot = serde_json::json!({ "events": [], "nextSeq": 0, "live": false });
        if send(tx, "snapshot", None, &snapshot) {
            send(tx, "end", None, &serde_json::json!({}));
        }
        return;
    };
    let (page, mut follower) = match after {
        None => {
            let mut page = read_back(ctx, &runs, None);
            let follower = page.follower.take();
            (page, follower)
        }
        Some(after) => {
            // A reconnect reads forward from the run its cursor is in.
            let from = runs
                .iter()
                .position(|run| run.work_id as u64 >= after >> SEQ_SHIFT)
                .unwrap_or(runs.len() - 1);
            let wanted = |event: &LogEvent| event.seq > after;
            let mut ring = Ring::new(SNAPSHOT_LIMIT);
            let mut follower = None;
            for run in &runs[from..] {
                follower = Some(read_run(ctx, run, &wanted, &mut ring));
            }
            let page = Page {
                events: ring.events.into_iter().collect(),
                omitted: ring.omitted,
                earlier_runs: 0,
                follower: None,
            };
            (page, follower)
        }
    };
    let Some(follower) = follower.as_mut() else {
        return;
    };
    let mut snapshot = serde_json::json!({
        "workId": last.work_id,
        "events": page.events,
        "nextSeq": follower.next_seq,
        "live": last.live,
    });
    if page.omitted > 0 {
        snapshot["omittedBefore"] = page.omitted.into();
    }
    if page.earlier_runs > 0 {
        snapshot["earlierRuns"] = page.earlier_runs.into();
    }
    if !send(tx, "snapshot", None, &snapshot) {
        return;
    }
    let mut run = last;
    while run.live {
        std::thread::sleep(POLL);
        if tx.is_closed() {
            return;
        }
        let Some(fresh) = state_of(ctx, run.work_id) else {
            return;
        };
        run = fresh;
        let mut open = true;
        follower.advance(&run.attempts, !run.live, &mut |event| {
            if open && after.is_none_or(|after| event.seq > after) {
                let seq = event.seq;
                let data = serde_json::to_value(&event).unwrap_or_default();
                open = send(tx, "event", Some(seq), &data);
            }
        });
        if !open {
            return;
        }
    }
    let mut end = serde_json::json!({ "exitCode": run.exit_code, "endedAt": run.ended_at });
    if let Some(usage) = run_usage(&ctx.store, run.work_id) {
        end["usage"] = usage;
    }
    send(tx, "end", None, &end);
}

/// The JSON of `before=<seq>`: the events of the runs before that number.
pub(super) fn earlier(ctx: &Ctx, before: u64) -> serde_json::Value {
    let runs = ctx
        .runs()
        .map(|runs| runs_before(runs, before))
        .unwrap_or_default();
    let page = read_back(ctx, &runs, Some(before));
    let mut body = serde_json::json!({ "events": page.events });
    if page.omitted > 0 {
        body["omittedBefore"] = page.omitted.into();
    }
    if page.earlier_runs > 0 {
        body["earlierRuns"] = page.earlier_runs.into();
    }
    body
}
