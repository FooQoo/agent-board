//! The reason the board's client gives for a denied permission request, which an adapter
//! passes on to its CLI when the CLI can carry one.

use serde_json::{Map, Value};

/// The reason in the reply's `_meta.board.denied`, when it gives one.
pub fn denied_reason(meta: Option<&Map<String, Value>>) -> Option<String> {
    meta?
        .get("board")?
        .get("denied")?
        .as_str()
        .filter(|text| !text.trim().is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_reason_of_a_denial_is_read_from_the_reply() {
        let meta = |value: Value| value.as_object().cloned();
        let denied = meta(json!({"board": {"denied": "This was not allowed: `make`."}}));
        assert_eq!(
            denied_reason(denied.as_ref()).as_deref(),
            Some("This was not allowed: `make`.")
        );
        assert_eq!(denied_reason(None), None);
        assert_eq!(denied_reason(meta(json!({"board": {}})).as_ref()), None);
        assert_eq!(
            denied_reason(meta(json!({"board": {"denied": " "}})).as_ref()),
            None
        );
    }
}
