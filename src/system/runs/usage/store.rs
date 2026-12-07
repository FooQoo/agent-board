//! Keeping the usage of attempts in `attempt_usage`, and reading it back by owner.

use std::collections::HashMap;

use rusqlite::{OptionalExtension, params};

use super::{AttemptUsage, Cost, RunUsage, Tokens, UsageTotal};
use crate::system::{runs::RunOwner, store::RuntimeError, store::RuntimeStore};

fn as_i64(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn as_u64(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

fn read_usage(row: &rusqlite::Row<'_>, at: usize) -> rusqlite::Result<RunUsage> {
    let amount: Option<f64> = row.get(at + 5)?;
    let currency: Option<String> = row.get(at + 6)?;
    Ok(RunUsage {
        tokens: Tokens {
            input: as_u64(row.get(at)?),
            output: as_u64(row.get(at + 1)?),
            cache_read: as_u64(row.get(at + 2)?),
            cache_write: as_u64(row.get(at + 3)?),
            thought: as_u64(row.get(at + 4)?),
        },
        cost: amount
            .zip(currency)
            .map(|(amount, currency)| Cost { amount, currency }),
    })
}

const USAGE_COLUMNS: &str = "u.input_tokens, u.output_tokens, u.cache_read_tokens,
     u.cache_write_tokens, u.thought_tokens, u.cost_amount, u.cost_currency";

impl RuntimeStore {
    /// Keep the usage of an attempt so far, replacing what was kept for it before. An attempt
    /// that is no longer in the database is left alone.
    pub fn record_attempt_usage(
        &self,
        attempt_id: i64,
        usage: &RunUsage,
        at: i64,
    ) -> Result<(), RuntimeError> {
        let t = &usage.tokens;
        let (amount, currency) = match &usage.cost {
            Some(cost) => (Some(cost.amount), Some(cost.currency.as_str())),
            None => (None, None),
        };
        self.write(|tx| {
            tx.execute(
                "INSERT INTO attempt_usage (attempt_id, input_tokens, output_tokens,
                     cache_read_tokens, cache_write_tokens, thought_tokens, cost_amount,
                     cost_currency, updated_at)
                 SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9
                 WHERE EXISTS (SELECT 1 FROM attempts WHERE id = ?1)
                 ON CONFLICT (attempt_id) DO UPDATE SET
                     input_tokens = excluded.input_tokens,
                     output_tokens = excluded.output_tokens,
                     cache_read_tokens = excluded.cache_read_tokens,
                     cache_write_tokens = excluded.cache_write_tokens,
                     thought_tokens = excluded.thought_tokens,
                     cost_amount = excluded.cost_amount,
                     cost_currency = excluded.cost_currency,
                     updated_at = excluded.updated_at",
                params![
                    attempt_id,
                    as_i64(t.input),
                    as_i64(t.output),
                    as_i64(t.cache_read),
                    as_i64(t.cache_write),
                    as_i64(t.thought),
                    amount,
                    currency,
                    at
                ],
            )?;
            Ok(())
        })
    }

    /// The usage kept for an attempt; `None` when it reported nothing.
    pub fn attempt_usage(&self, attempt_id: i64) -> Result<Option<RunUsage>, RuntimeError> {
        self.read(|conn| {
            Ok(conn
                .query_row(
                    &format!("SELECT {USAGE_COLUMNS} FROM attempt_usage u WHERE u.attempt_id = ?1"),
                    [attempt_id],
                    |row| read_usage(row, 0),
                )
                .optional()?)
        })
    }

    /// The usage of every attempt of an owner's runs (a card's, a request's, or an epic's), in
    /// the order they started. [`total`] adds them up.
    pub fn owner_usage(
        &self,
        project_id: &str,
        owner: &RunOwner,
    ) -> Result<Vec<AttemptUsage>, RuntimeError> {
        let (task_id, request_id) = owner.columns();
        self.read(|conn| {
            let mut statement = conn.prepare(&format!(
                "SELECT b.work_id, a.id, s.provider, u.attempt_id IS NOT NULL, {USAGE_COLUMNS}
                 FROM board_runs b
                 JOIN sessions s ON s.work_id = b.work_id
                 JOIN attempts a ON a.session_id = s.id
                 LEFT JOIN attempt_usage u ON u.attempt_id = a.id
                 WHERE b.project_id = ?1
                   AND ((?2 IS NOT NULL AND b.task_id = ?2)
                        OR (?3 IS NOT NULL AND b.request_id = ?3))
                 ORDER BY b.work_id, s.id, a.epoch, a.id"
            ))?;
            let rows = statement.query_map(params![project_id, task_id, request_id], |row| {
                let recorded: bool = row.get(3)?;
                Ok(AttemptUsage {
                    work_id: row.get(0)?,
                    attempt_id: row.get(1)?,
                    provider: row.get(2)?,
                    usage: if recorded {
                        Some(read_usage(row, 4)?)
                    } else {
                        None
                    },
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    /// The usage of every attempt of an epic's run; empty when the epic has no run.
    pub fn epic_run_usage(
        &self,
        project_id: &str,
        epic_id: &str,
    ) -> Result<Vec<AttemptUsage>, RuntimeError> {
        match self.epic_run(project_id, epic_id)? {
            Some(run) => self.owner_usage(project_id, &RunOwner::Epic(run.run_key)),
            None => Ok(Vec::new()),
        }
    }
}

impl RuntimeStore {
    /// The usage of one run (work item), added up over its attempts.
    pub fn work_usage(&self, work_id: i64) -> Result<UsageTotal, RuntimeError> {
        self.read(|conn| {
            let mut statement = conn.prepare(&format!(
                "SELECT u.attempt_id IS NOT NULL, {USAGE_COLUMNS}
                 FROM sessions s
                 JOIN attempts a ON a.session_id = s.id
                 LEFT JOIN attempt_usage u ON u.attempt_id = a.id
                 WHERE s.work_id = ?1"
            ))?;
            let rows = statement.query_map([work_id], |row| {
                let recorded: bool = row.get(0)?;
                Ok(if recorded {
                    Some(read_usage(row, 1)?)
                } else {
                    None
                })
            })?;
            let mut sum = UsageTotal::default();
            for usage in rows {
                sum.add(usage?.as_ref());
            }
            Ok(sum)
        })
    }

    /// The usage of every card of a project that has run, added up over all its runs, from one
    /// query. A card that never ran has no entry. Epic and request runs are not included.
    pub fn project_card_usage(
        &self,
        project_id: &str,
    ) -> Result<HashMap<i64, UsageTotal>, RuntimeError> {
        self.read(|conn| {
            let mut statement = conn.prepare(&format!(
                "SELECT b.task_id, u.attempt_id IS NOT NULL, {USAGE_COLUMNS}
                 FROM board_runs b
                 JOIN sessions s ON s.work_id = b.work_id
                 JOIN attempts a ON a.session_id = s.id
                 LEFT JOIN attempt_usage u ON u.attempt_id = a.id
                 WHERE b.project_id = ?1 AND b.task_id > 0
                 ORDER BY b.task_id, b.work_id, s.id, a.epoch, a.id"
            ))?;
            let rows = statement.query_map([project_id], |row| {
                let recorded: bool = row.get(1)?;
                let usage = if recorded {
                    Some(read_usage(row, 2)?)
                } else {
                    None
                };
                Ok((row.get::<_, i64>(0)?, usage))
            })?;
            let mut cards: HashMap<i64, UsageTotal> = HashMap::new();
            for row in rows {
                let (task, usage) = row?;
                cards.entry(task).or_default().add(usage.as_ref());
            }
            Ok(cards)
        })
    }
}
