//! The open-ended epics: buckets that sort stray work, not plans with an order. Their cards run
//! one by one, each on its own, and the epics are never closed. The web UI keeps the same list in
//! `web/src/shared/model/openEndedEpic.ts`.

/// The IDs of the open-ended epics.
const OPEN_ENDED_EPICS: [&str; 2] = ["BUG", "ENHANCEMENT"];

/// Whether the epic `id` is open-ended: its cards keep no order and run one by one.
pub fn is_open_ended_epic(id: &str) -> bool {
    OPEN_ENDED_EPICS.contains(&id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_bug_and_enhancement_epics_are_open_ended() {
        assert!(is_open_ended_epic("BUG"));
        assert!(is_open_ended_epic("ENHANCEMENT"));
        assert!(!is_open_ended_epic("E19"));
        assert!(!is_open_ended_epic("bug"));
    }
}
