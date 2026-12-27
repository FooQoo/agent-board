//! One-line, length-limited text for the progress table.

/// Longest plan content or condition in the table, in characters.
const PLAN_LIMIT: usize = 300;

/// A plan's content or condition on one line, cut to `PLAN_LIMIT` characters.
pub(super) fn short_plan(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    cut(&flat, PLAN_LIMIT)
}

fn cut(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let kept: String = text.chars().take(limit).collect();
    format!("{kept}…")
}
