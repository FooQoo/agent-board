//! The runs that could not continue with their answers, and when the board tries them again.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long the board waits before trying again to continue a run that could not continue.
const RETRY_AFTER: Duration = Duration::from_secs(30);

/// A run that could not continue: when that was found, and for which answers the card's history
/// already says so.
struct Blocked {
    at: Instant,
    written: Vec<String>,
}

/// A project and a target (see `Target::key`).
pub(super) type Key = (String, String);

type BlockedMap = HashMap<Key, Blocked>;
static BLOCKED: Mutex<Option<BlockedMap>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut BlockedMap) -> T) -> T {
    let mut guard = BLOCKED.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(HashMap::new))
}

/// Whether the run was found unable to continue lately, so the board waits before it tries again.
pub(super) fn cooling(key: &Key) -> bool {
    with(|map| map.get(key).is_some_and(|b| b.at.elapsed() < RETRY_AFTER))
}

/// Forgets the run: it continued, or has nothing left to give.
pub(super) fn clear(key: &Key) {
    with(|map| map.remove(key));
}

/// Remembers that the run cannot continue; whether the history has to say it. It says it once
/// for each answer, whatever the reason reads like on a later try (it may carry changing
/// values), so a refusal that lasts writes one line for its batch of answers.
pub(super) fn remember(key: Key, ids: &[String]) -> bool {
    with(|map| {
        let mut written = map.remove(&key).map(|b| b.written).unwrap_or_default();
        let new = ids.iter().any(|id| !written.contains(id));
        for id in ids {
            if !written.contains(id) {
                written.push(id.clone());
            }
        }
        map.insert(
            key,
            Blocked {
                at: Instant::now(),
                written,
            },
        );
        new
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_answers_are_written_once_whatever_the_reason_says() {
        let key = ("p".to_owned(), "card:900".to_owned());
        let q1 = vec!["Q-1".to_owned()];
        assert!(remember(key.clone(), &q1));
        // A later try finds the reason worded differently: still one line.
        assert!(!remember(key.clone(), &q1));
        // A new answer is news again.
        let both = vec!["Q-1".to_owned(), "Q-2".to_owned()];
        assert!(remember(key.clone(), &both));
        assert!(!remember(key.clone(), &both));
        assert!(cooling(&key));
        clear(&key);
        assert!(!cooling(&key));
    }
}
