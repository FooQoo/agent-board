//! The usage `ls --json` and `show` add to a card: its tokens and the cost the provider
//! reported, read from the run database. A database that cannot be read leaves the usage out
//! (`null`, which also stands for "not recorded") instead of failing the command.

use serde_json::{Value, json};

use crate::business::store::FileStore;
use crate::business::store::model::TaskView;
use crate::domain::ProjectId;
use crate::system::runs::usage::view;

/// `tasks` as JSON, each with `"usage"`: the total of the card's runs, or `null`.
pub fn tasks_json(files: &FileStore, project: &ProjectId, tasks: &[TaskView]) -> Value {
    let totals = view::store_for_reading(files.shared_dir())
        .and_then(|store| view::card_totals_json(&store, project.as_str()).ok())
        .unwrap_or_default();
    let mut list = serde_json::to_value(tasks).unwrap_or(Value::Null);
    if let Some(items) = list.as_array_mut() {
        for (item, task) in items.iter_mut().zip(tasks) {
            item["usage"] = totals.get(&task.id).cloned().unwrap_or(Value::Null);
        }
    }
    list
}

/// `{"usage": …, "runs": […]}` of one card; `null` and no runs when it cannot be read.
pub fn card(files: &FileStore, project: &ProjectId, id: i64) -> Value {
    view::store_for_reading(files.shared_dir())
        .and_then(|store| view::card_usage(&store, project.as_str(), id).ok())
        .unwrap_or_else(|| json!({"usage": null, "runs": []}))
}

/// The usage section of `show`: empty when the card never ran or nothing could be read.
pub fn text(card: &Value) -> String {
    let runs = card["runs"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    if runs.is_empty() {
        return String::new();
    }
    let mut out = String::from("Usage:\n");
    out.push_str(&format!("  Total: {}\n", line(&card["usage"])));
    for run in runs {
        out.push_str(&format!(
            "  Run {}: {}\n",
            run["run"].as_u64().unwrap_or(0),
            line(&run["usage"])
        ));
    }
    out
}

fn line(usage: &Value) -> String {
    if usage.is_null() {
        return "not recorded".to_string();
    }
    let t = &usage["tokens"];
    let n = |name: &str| t[name].as_u64().unwrap_or(0);
    let mut text = format!(
        "{} tokens (input {}, output {}, cache read {}, cache write {})",
        n("total"),
        n("input"),
        n("output"),
        n("cacheRead"),
        n("cacheWrite")
    );
    for cost in usage["costs"].as_array().into_iter().flatten() {
        text.push_str(&format!(
            ", cost {} {}",
            cost["amount"],
            cost["currency"].as_str().unwrap_or("")
        ));
    }
    let missing = usage["unrecordedAttempts"].as_u64().unwrap_or(0);
    if missing > 0 {
        text.push_str(&format!(", {missing} attempt(s) not recorded"));
    }
    text
}
