//! Who is writing right now, for the history entries a write adds.
//!
//! An approved orchestrator's writes carry `by: orchestrator` in their history entries, so a
//! reader can tell them from the assigned agent's and from a person's. The actor (`ai` or
//! `human`) is unchanged. The mark belongs to the thread that does the file work: the server sets
//! it around the blocking work of an orchestrator's request, and a command that runs with an
//! orchestrator's secret sets it for itself.

use std::cell::Cell;

/// The `by` value of an orchestrator's history entries.
pub const ORCHESTRATOR: &str = "orchestrator";

thread_local! {
    static BY_ORCHESTRATOR: Cell<bool> = const { Cell::new(false) };
}

/// The `by` of a history entry written on this thread now: `Some("orchestrator")` while an
/// orchestrator writes, `None` otherwise.
pub fn by() -> Option<String> {
    BY_ORCHESTRATOR
        .with(Cell::get)
        .then(|| ORCHESTRATOR.to_string())
}

/// Mark this thread as an orchestrator's for the rest of its life. A command that runs with an
/// orchestrator's secret is one process and one operation, so it never needs to be unmarked.
pub fn mark_current_thread() {
    BY_ORCHESTRATOR.with(|flag| flag.set(true));
}

/// Marks this thread as writing for an orchestrator until the guard is dropped.
pub struct OrchestratorWrites(bool);

/// Mark this thread as an orchestrator's when `orchestrator` is true; the mark ends with the guard.
pub fn enter(orchestrator: bool) -> OrchestratorWrites {
    let before = BY_ORCHESTRATOR.with(|flag| flag.replace(orchestrator));
    OrchestratorWrites(before)
}

impl Drop for OrchestratorWrites {
    fn drop(&mut self) {
        BY_ORCHESTRATOR.with(|flag| flag.set(self.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_lasts_as_long_as_the_guard() {
        assert_eq!(by(), None);
        {
            let _guard = enter(true);
            assert_eq!(by().as_deref(), Some("orchestrator"));
            {
                let _inner = enter(false);
                assert_eq!(by(), None);
            }
            assert_eq!(by().as_deref(), Some("orchestrator"));
        }
        assert_eq!(by(), None);
    }
}
