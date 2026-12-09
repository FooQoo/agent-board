//! The ledger of automatic recovery (`board_recovery`): how often the board has retried the run
//! of an owner for each kind of stop. The bounds themselves live with the server's recovery
//! sweep; the store only counts, and forgets what is old or no longer true.

use rusqlite::{OptionalExtension, params};

use crate::system::{runs::RunOwner, store::RuntimeError, store::RuntimeStore};

/// What the ledger holds for one kind of stop of an owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryRow {
    pub kind: String,
    pub attempts: u32,
    pub first_at: i64,
    pub last_at: i64,
    /// What the owner had achieved at the last attempt.
    pub progress: i64,
    /// The agents the owner was taken away from.
    pub left_agents: Vec<String>,
    /// The question the board raised, on the `raised` row.
    pub question_id: String,
}

impl RuntimeStore {
    /// The ledger rows of an owner.
    pub fn recovery_rows(
        &self,
        project_id: &str,
        owner: &RunOwner,
    ) -> Result<Vec<RecoveryRow>, RuntimeError> {
        self.read(|conn| {
            let mut statement = conn.prepare(
                "SELECT kind, attempts, first_at, last_at, progress, left_agents, question_id
                 FROM board_recovery WHERE project_id = ?1 AND owner = ?2 ORDER BY kind",
            )?;
            let rows = statement
                .query_map(params![project_id, owner.key()], |row| {
                    let left: String = row.get(5)?;
                    Ok(RecoveryRow {
                        kind: row.get(0)?,
                        attempts: row.get(1)?,
                        first_at: row.get(2)?,
                        last_at: row.get(3)?,
                        progress: row.get(4)?,
                        left_agents: left.split_whitespace().map(str::to_owned).collect(),
                        question_id: row.get(6)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    /// Counts one more attempt of `kind` for the owner and returns how many there are now.
    /// `progress` is what the owner has achieved at this moment, and `left` an agent the owner
    /// was taken away from, which is added to the ones the row remembers.
    pub fn record_recovery(
        &self,
        project_id: &str,
        owner: &RunOwner,
        kind: &str,
        now: i64,
        progress: i64,
        left: Option<&str>,
    ) -> Result<u32, RuntimeError> {
        self.write(|tx| {
            Ok(tx.query_row(
                "INSERT INTO board_recovery
                     (project_id, owner, kind, attempts, first_at, last_at, progress, left_agents)
                 VALUES (?1, ?2, ?3, 1, ?4, ?4, ?5, COALESCE(?6, ''))
                 ON CONFLICT(project_id, owner, kind) DO UPDATE SET
                     attempts = attempts + 1, last_at = ?4, progress = ?5,
                     left_agents = CASE WHEN ?6 IS NULL THEN left_agents
                                        ELSE trim(left_agents || ' ' || ?6) END
                 RETURNING attempts",
                params![project_id, owner.key(), kind, now, progress, left],
                |row| row.get(0),
            )?)
        })
    }

    /// Keeps the question raised for the owner on its `raised` row.
    pub fn set_recovery_question(
        &self,
        project_id: &str,
        owner: &RunOwner,
        question_id: &str,
    ) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "UPDATE board_recovery SET question_id = ?3
                 WHERE project_id = ?1 AND owner = ?2 AND kind = 'raised'",
                params![project_id, owner.key(), question_id],
            )?;
            Ok(())
        })
    }

    /// The owner the question `question_id` was raised for, when the board raised it.
    pub fn recovery_owner_of(
        &self,
        project_id: &str,
        question_id: &str,
    ) -> Result<Option<RunOwner>, RuntimeError> {
        self.read(|conn| {
            let key: Option<String> = conn
                .query_row(
                    "SELECT owner FROM board_recovery
                     WHERE project_id = ?1 AND kind = 'raised' AND question_id = ?2",
                    params![project_id, question_id],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(key.and_then(|key| RunOwner::parse(&key)))
        })
    }

    /// Forgets the attempts the ledger holds for the owner: it made progress, or a person took
    /// it over. The hard cap (`cap`) and the question the board raised (`raised`) stay: the
    /// first bounds the recoveries whatever the progress, the second is how the answer finds its
    /// owner (see `clear_raised`).
    pub fn clear_recovery(&self, project_id: &str, owner: &RunOwner) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "DELETE FROM board_recovery WHERE project_id = ?1 AND owner = ?2
                 AND kind NOT IN ('cap', 'raised')",
                params![project_id, owner.key()],
            )?;
            Ok(())
        })
    }

    /// Forgets the question the board raised for the owner: it was answered, withdrawn, or
    /// taken over.
    pub fn clear_raised(&self, project_id: &str, owner: &RunOwner) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "DELETE FROM board_recovery WHERE project_id = ?1 AND owner = ?2
                 AND kind = 'raised'",
                params![project_id, owner.key()],
            )?;
            Ok(())
        })
    }

    /// Forgets the question the board raised for the owner only while the `raised` row still
    /// names `question_id`: the action of an answer clears its own question, and never one the
    /// board raised after it.
    pub fn clear_raised_question(
        &self,
        project_id: &str,
        owner: &RunOwner,
        question_id: &str,
    ) -> Result<(), RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "DELETE FROM board_recovery WHERE project_id = ?1 AND owner = ?2
                 AND kind = 'raised' AND question_id = ?3",
                params![project_id, owner.key(), question_id],
            )?;
            Ok(())
        })
    }

    /// Drops the attempt rows whose last attempt is before `before`; returns how many. The row
    /// of a raised question is kept for as long as the question is open (a question held in sleep
    /// mode is answered hours later), and the cap row ages by its own window.
    pub fn expire_recovery(&self, before: i64) -> Result<usize, RuntimeError> {
        self.write(|tx| {
            Ok(tx.execute(
                "DELETE FROM board_recovery WHERE last_at < ?1 AND kind NOT IN ('cap', 'raised')",
                params![before],
            )?)
        })
    }

    /// Counts one automatic recovery of the owner against its hard cap and returns how many
    /// there are in the window that began at the first of them. A window older than `window`
    /// seconds starts again.
    pub fn record_cap(
        &self,
        project_id: &str,
        owner: &RunOwner,
        now: i64,
        window: i64,
    ) -> Result<u32, RuntimeError> {
        self.write(|tx| {
            tx.execute(
                "DELETE FROM board_recovery WHERE project_id = ?1 AND owner = ?2
                 AND kind = 'cap' AND first_at < ?3",
                params![project_id, owner.key(), now - window],
            )?;
            Ok(tx.query_row(
                "INSERT INTO board_recovery
                     (project_id, owner, kind, attempts, first_at, last_at)
                 VALUES (?1, ?2, 'cap', 1, ?3, ?3)
                 ON CONFLICT(project_id, owner, kind) DO UPDATE SET
                     attempts = attempts + 1, last_at = ?3
                 RETURNING attempts",
                params![project_id, owner.key(), now],
                |row| row.get(0),
            )?)
        })
    }

    /// How many automatic recoveries of the owner count against its hard cap now.
    pub fn cap_count(
        &self,
        project_id: &str,
        owner: &RunOwner,
        now: i64,
        window: i64,
    ) -> Result<u32, RuntimeError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT attempts FROM board_recovery WHERE project_id = ?1 AND owner = ?2
                     AND kind = 'cap' AND first_at >= ?3",
                    params![project_id, owner.key(), now - window],
                    |row| row.get(0),
                )
                .optional()?
                .unwrap_or(0))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, RuntimeStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = RuntimeStore::open(&dir.path().join(crate::brand::DB_FILE)).unwrap();
        (dir, store)
    }

    #[test]
    fn attempts_are_counted_per_owner_and_kind() {
        let (_dir, store) = store();
        let card = RunOwner::Card(7);
        assert_eq!(
            store
                .record_recovery("p", &card, "failed", 10, 1, None)
                .unwrap(),
            1
        );
        assert_eq!(
            store
                .record_recovery("p", &card, "failed", 20, 1, None)
                .unwrap(),
            2
        );
        assert_eq!(
            store
                .record_recovery("p", &card, "stalled", 30, 1, None)
                .unwrap(),
            1
        );
        let other = RunOwner::Card(8);
        assert_eq!(
            store
                .record_recovery("p", &other, "failed", 40, 0, None)
                .unwrap(),
            1
        );
        let rows = store.recovery_rows("p", &card).unwrap();
        let failed = rows.iter().find(|row| row.kind == "failed").unwrap();
        assert_eq!(
            (failed.attempts, failed.first_at, failed.last_at),
            (2, 10, 20)
        );
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn the_agents_left_are_remembered_and_progress_forgets_them() {
        let (_dir, store) = store();
        let card = RunOwner::Card(7);
        store
            .record_recovery("p", &card, "switch", 10, 0, Some("A-1"))
            .unwrap();
        store
            .record_recovery("p", &card, "switch", 20, 0, Some("A-2"))
            .unwrap();
        let rows = store.recovery_rows("p", &card).unwrap();
        assert_eq!(rows[0].left_agents, vec!["A-1", "A-2"]);
        store.clear_recovery("p", &card).unwrap();
        assert!(store.recovery_rows("p", &card).unwrap().is_empty());
    }

    #[test]
    fn a_raised_question_leads_back_to_its_owner() {
        let (_dir, store) = store();
        let card = RunOwner::Card(7);
        store
            .record_recovery("p", &card, "raised", 10, 0, None)
            .unwrap();
        store.set_recovery_question("p", &card, "Q-4").unwrap();
        assert_eq!(store.recovery_owner_of("p", "Q-4").unwrap(), Some(card));
        assert_eq!(store.recovery_owner_of("p", "Q-5").unwrap(), None);
        assert_eq!(store.recovery_owner_of("other", "Q-4").unwrap(), None);
    }

    #[test]
    fn a_raised_question_and_the_cap_outlive_the_window_and_the_progress() {
        let (_dir, store) = store();
        let card = RunOwner::Card(7);
        store
            .record_recovery("p", &card, "raised", 10, 0, None)
            .unwrap();
        store.set_recovery_question("p", &card, "Q-4").unwrap();
        store
            .record_recovery("p", &card, "failed", 10, 0, None)
            .unwrap();
        assert_eq!(store.record_cap("p", &card, 10, 86_400).unwrap(), 1);
        assert_eq!(store.record_cap("p", &card, 20, 86_400).unwrap(), 2);
        store.expire_recovery(i64::MAX).unwrap();
        store.clear_recovery("p", &card).unwrap();
        let kinds: Vec<String> = store
            .recovery_rows("p", &card)
            .unwrap()
            .into_iter()
            .map(|row| row.kind)
            .collect();
        assert_eq!(kinds, vec!["cap", "raised"]);
        assert_eq!(
            store.recovery_owner_of("p", "Q-4").unwrap(),
            Some(card.clone())
        );
        assert_eq!(store.cap_count("p", &card, 30, 86_400).unwrap(), 2);
        // The window ends: the cap counts from the next recovery on.
        assert_eq!(store.cap_count("p", &card, 100_000, 86_400).unwrap(), 0);
        assert_eq!(store.record_cap("p", &card, 100_000, 86_400).unwrap(), 1);
        store.clear_raised("p", &card).unwrap();
        assert_eq!(store.recovery_owner_of("p", "Q-4").unwrap(), None);
    }

    #[test]
    fn an_answer_clears_only_its_own_question() {
        let (_dir, store) = store();
        let card = RunOwner::Card(7);
        store
            .record_recovery("p", &card, "raised", 10, 0, None)
            .unwrap();
        store.set_recovery_question("p", &card, "Q-5").unwrap();
        // The action of the answer to an earlier question leaves the later one alone.
        store.clear_raised_question("p", &card, "Q-4").unwrap();
        assert_eq!(
            store.recovery_owner_of("p", "Q-5").unwrap(),
            Some(card.clone())
        );
        store.clear_raised_question("p", &card, "Q-5").unwrap();
        assert_eq!(store.recovery_owner_of("p", "Q-5").unwrap(), None);
    }

    #[test]
    fn old_rows_expire() {
        let (_dir, store) = store();
        let card = RunOwner::Card(7);
        store
            .record_recovery("p", &card, "failed", 10, 0, None)
            .unwrap();
        store
            .record_recovery("p", &RunOwner::Card(8), "failed", 100, 0, None)
            .unwrap();
        assert_eq!(store.expire_recovery(50).unwrap(), 1);
        assert!(store.recovery_rows("p", &card).unwrap().is_empty());
        assert_eq!(
            store.recovery_rows("p", &RunOwner::Card(8)).unwrap().len(),
            1
        );
    }
}
