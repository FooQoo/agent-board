use serde_json::json;

use rusqlite::params;

use super::*;
use crate::system::runs::RunOwner;
use crate::system::store::RuntimeStore;
use crate::system::store::{NewWork, WorkId, WorkKind};

pub(super) struct Board {
    _dir: tempfile::TempDir,
    pub(super) store: RuntimeStore,
    workspace: std::path::PathBuf,
}

pub(super) fn board() -> Board {
    let dir = tempfile::tempdir().unwrap();
    let store = RuntimeStore::open(&dir.path().join(crate::brand::DB_FILE)).unwrap();
    let workspace = dir.path().join("ws");
    std::fs::create_dir(&workspace).unwrap();
    Board {
        _dir: dir,
        store,
        workspace,
    }
}

impl Board {
    /// A run of `task` (a card number, or an epic's run key) with one session.
    pub(super) fn run(&self, task: i64) -> (WorkId, i64) {
        let work = self
            .store
            .create_work(NewWork {
                project_id: "p",
                workspace: &self.workspace,
                kind: WorkKind::Task,
                parent_epic_id: None,
                title: "t",
                rank: 1,
            })
            .unwrap()
            .id;
        self.store.link_board_run(work, "p", task).unwrap();
        let conn = self.store.connect().unwrap();
        conn.execute(
            "INSERT INTO sessions (work_id, phase, provider) VALUES (?1, 'execution', 'codex')",
            [work.0],
        )
        .unwrap();
        (work, conn.last_insert_rowid())
    }

    /// An attempt of `session` at `epoch`.
    pub(super) fn attempt(&self, session: i64, epoch: i64) -> i64 {
        let conn = self.store.connect().unwrap();
        conn.execute(
            "INSERT INTO attempts (session_id, epoch, state, owner_token)
             VALUES (?1, ?2, 'finished', 'tok')",
            params![session, epoch],
        )
        .unwrap();
        conn.last_insert_rowid()
    }
}

pub(super) fn usage(input: u64, output: u64, cost: Option<f64>) -> RunUsage {
    RunUsage {
        tokens: Tokens {
            input,
            output,
            cache_read: 10,
            cache_write: 1,
            thought: 2,
        },
        cost: cost.map(|amount| Cost {
            amount,
            currency: "USD".into(),
        }),
    }
}

#[test]
fn acp_usage_and_cost_are_read_and_written_in_the_same_shape() {
    let tokens = Tokens {
        input: 3,
        output: 4,
        cache_read: 5,
        cache_write: 6,
        thought: 1,
    };
    let acp = tokens.to_acp();
    assert_eq!(acp["totalTokens"], 18);
    assert_eq!(Tokens::from_acp(&acp), Some(tokens));
    assert_eq!(
        Tokens::from_acp(&json!({"outputTokens": 9})),
        Some(Tokens {
            output: 9,
            ..Tokens::default()
        })
    );
    assert_eq!(Tokens::from_acp(&json!({"used": 1})), None);
    assert_eq!(
        Cost::from_acp(&json!({"amount": 0.5, "currency": "USD"})),
        Some(Cost {
            amount: 0.5,
            currency: "USD".into()
        })
    );
    assert_eq!(Cost::from_acp(&json!({"amount": 0.5})), None);
    assert_eq!(
        Cost::from_acp(&json!({"amount": -1, "currency": "USD"})),
        None
    );
}

#[test]
fn every_attempt_of_a_card_keeps_its_own_usage_and_they_add_up() {
    let board = board();
    let (first_run, session) = board.run(7);
    let first = board.attempt(session, 1);
    // A recovery of the same session, and a later run (a resume) in a new work item.
    let retry = board.attempt(session, 2);
    let (second_run, later_session) = board.run(7);
    let resumed = board.attempt(later_session, 1);
    // Another card's run is not counted.
    let (_, other_session) = board.run(8);
    let other = board.attempt(other_session, 1);

    board
        .store
        .record_attempt_usage(first, &usage(1, 1, Some(0.25)), 10)
        .unwrap();
    // A later report replaces the earlier one.
    board
        .store
        .record_attempt_usage(first, &usage(100, 20, Some(0.5)), 11)
        .unwrap();
    board
        .store
        .record_attempt_usage(resumed, &usage(50, 5, None), 12)
        .unwrap();
    board
        .store
        .record_attempt_usage(other, &usage(9, 9, Some(9.0)), 13)
        .unwrap();

    let attempts = board.store.owner_usage("p", &RunOwner::Card(7)).unwrap();
    let ids: Vec<(i64, i64)> = attempts.iter().map(|a| (a.work_id, a.attempt_id)).collect();
    assert_eq!(
        ids,
        vec![
            (first_run.0, first),
            (first_run.0, retry),
            (second_run.0, resumed)
        ]
    );
    assert_eq!(attempts[0].usage, Some(usage(100, 20, Some(0.5))));
    // The retry reported nothing: it has no usage, which is not zero.
    assert_eq!(attempts[1].usage, None);
    assert_eq!(attempts[2].provider, "codex");

    let sum = total(&attempts);
    assert_eq!(sum.tokens.input, 150);
    assert_eq!(sum.tokens.output, 25);
    assert_eq!(sum.tokens.cache_read, 20);
    assert_eq!(sum.tokens.total(), 150 + 25 + 20 + 2);
    assert_eq!(
        sum.costs,
        vec![Cost {
            amount: 0.5,
            currency: "USD".into()
        }]
    );
    assert_eq!((sum.recorded, sum.unrecorded), (2, 1));
    assert_eq!(board.store.attempt_usage(retry).unwrap(), None);
}

#[test]
fn an_epic_run_keeps_its_usage_like_a_card_run() {
    let board = board();
    assert!(board.store.epic_run_usage("p", "E").unwrap().is_empty());
    let key = board.store.epic_run_key("p", "E", 1).unwrap();
    let (_, session) = board.run(key);
    let attempt = board.attempt(session, 1);
    board
        .store
        .record_attempt_usage(attempt, &usage(7, 3, Some(0.1)), 5)
        .unwrap();
    let attempts = board.store.epic_run_usage("p", "E").unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].usage, Some(usage(7, 3, Some(0.1))));
}

#[test]
fn usage_for_a_missing_attempt_is_ignored_and_goes_with_its_attempt() {
    let board = board();
    board
        .store
        .record_attempt_usage(999, &usage(1, 1, None), 1)
        .unwrap();
    assert_eq!(board.store.attempt_usage(999).unwrap(), None);

    let (_, session) = board.run(3);
    let attempt = board.attempt(session, 1);
    board
        .store
        .record_attempt_usage(attempt, &usage(1, 1, None), 1)
        .unwrap();
    // Deleting the attempt (as the purge of a deleted card does) takes its usage with it.
    let conn = board.store.connect().unwrap();
    conn.execute("DELETE FROM attempts WHERE id = ?1", [attempt])
        .unwrap();
    let left: i64 = conn
        .query_row("SELECT count(*) FROM attempt_usage", [], |row| row.get(0))
        .unwrap();
    assert_eq!(left, 0);
}
