//! The JSON a reader gets for usage: the web API, the run log, and the CLI build it here, so
//! they agree. An object without any recorded attempt is `null`: not recorded, which is not zero.

use std::collections::HashMap;

use chrono::{DateTime, SecondsFormat};
use serde_json::{Value, json};

use super::UsageTotal;
use crate::system::{runs::RunOwner, store::RuntimeError, store::RuntimeStore};

/// The usage of `total` as JSON, or `null` when no attempt recorded one.
pub fn usage_json(total: &UsageTotal) -> Value {
    if total.recorded == 0 {
        return Value::Null;
    }
    json!({
        "tokens": {
            "input": total.tokens.input,
            "output": total.tokens.output,
            "cacheRead": total.tokens.cache_read,
            "cacheWrite": total.tokens.cache_write,
            "thought": total.tokens.thought,
            "total": total.tokens.total(),
        },
        "costs": total
            .costs
            .iter()
            .map(|cost| json!({"amount": cost.amount, "currency": cost.currency}))
            .collect::<Vec<_>>(),
        "recordedAttempts": total.recorded,
        "unrecordedAttempts": total.unrecorded,
    })
}

fn time(seconds: i64) -> Option<String> {
    DateTime::from_timestamp(seconds, 0).map(|at| at.to_rfc3339_opts(SecondsFormat::Secs, true))
}

/// A card's usage: `{"usage": …, "runs": [{"run", "workId", "startedAt", "endedAt", "usage"}]}`.
/// The runs follow the run log's order and numbers. A card that never ran has no runs.
pub fn card_usage(
    store: &RuntimeStore,
    project_id: &str,
    task_id: i64,
) -> Result<Value, RuntimeError> {
    let owner = RunOwner::Card(task_id);
    let runs = store.owner_runs(project_id, &owner)?;
    let attempts = store.owner_usage(project_id, &owner)?;
    let mut all = UsageTotal::default();
    let mut by_work: HashMap<i64, UsageTotal> = HashMap::new();
    for attempt in &attempts {
        all.add(attempt.usage.as_ref());
        by_work
            .entry(attempt.work_id)
            .or_default()
            .add(attempt.usage.as_ref());
    }
    let runs: Vec<Value> = runs
        .iter()
        .map(|run| {
            let mut item = json!({
                "run": run.ordinal,
                "workId": run.work_id,
                "startedAt": time(run.started_at),
                "usage": by_work.get(&run.work_id).map_or(Value::Null, usage_json),
            });
            if let Some(ended) = run.ended_at.and_then(time) {
                item["endedAt"] = ended.into();
            }
            item
        })
        .collect();
    Ok(json!({"usage": usage_json(&all), "runs": runs}))
}

/// An epic's usage: the cards `card_ids` (every card the board lists in it), its own run, and
/// both added up.
pub fn epic_usage(
    store: &RuntimeStore,
    project_id: &str,
    epic_id: &str,
    card_ids: &[i64],
) -> Result<Value, RuntimeError> {
    let per_card = store.project_card_usage(project_id)?;
    let mut cards = UsageTotal::default();
    for id in card_ids {
        if let Some(total) = per_card.get(id) {
            cards.merge(total);
        }
    }
    let run = super::total(&store.epic_run_usage(project_id, epic_id)?);
    let mut both = cards.clone();
    both.merge(&run);
    Ok(json!({
        "total": usage_json(&both),
        "cards": usage_json(&cards),
        "run": usage_json(&run),
        "cardCount": card_ids.len(),
    }))
}

/// The run database for reading usage: `None` when it does not exist or is at another schema,
/// so a reader that only shows usage can leave it out. Nothing is created or migrated.
pub fn store_for_reading(shared: &std::path::Path) -> Option<RuntimeStore> {
    let database = crate::system::mode::data_dir_of(shared).join(crate::brand::DB_FILE);
    crate::system::runs::state::open_read_only(&database)?;
    RuntimeStore::open(&database).ok()
}

/// The usage of each card of a project that has run, as JSON (or `null`), by card number, from
/// one query. A card missing from the map has not run.
pub fn card_totals_json(
    store: &RuntimeStore,
    project_id: &str,
) -> Result<HashMap<i64, Value>, RuntimeError> {
    Ok(store
        .project_card_usage(project_id)?
        .iter()
        .map(|(task, total)| (*task, usage_json(total)))
        .collect())
}
