//! Whether the board has registered a task. Every save of the board writes the digest of
//! TASK.md into `task.json`; a task folder another program placed has none, and is loaded only
//! once its TASK.md lists at least one valid acceptance condition.

use crate::business::store::model::{Problem, TaskView};

/// The reason a new task without a valid acceptance condition is left out of the board.
pub const UNREGISTERED_REASON: &str = "A new task needs at least one valid acceptance condition. \
     It is not registered until TASK.md lists one.";

/// The problem that keeps a task off the board: it was never saved by the board
/// (`registered` is false) and its TASK.md has no valid acceptance condition.
pub(super) fn unregistered(registered: bool, view: &TaskView, md_label: &str) -> Option<Problem> {
    (!registered && (view.acceptance_error || view.acceptance.is_empty())).then(|| Problem {
        file: md_label.to_string(),
        field: "acceptance".into(),
        reason: UNREGISTERED_REASON.into(),
    })
}

/// Whether the `task.json` bytes were saved by the board, read without checking the file: a
/// file that no longer parses still shows the digest key the board wrote.
pub(crate) fn task_json_registered(bytes: &[u8]) -> bool {
    match serde_json::from_slice::<serde_json::Value>(bytes) {
        Ok(value) => value
            .get("contentDigest")
            .is_some_and(serde_json::Value::is_string),
        Err(_) => bytes
            .windows(b"\"contentDigest\"".len())
            .any(|window| window == b"\"contentDigest\""),
    }
}
