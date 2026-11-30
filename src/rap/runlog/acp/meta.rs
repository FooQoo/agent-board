//! Where an ACP agent puts its own name for a tool. ACP leaves `_meta` to the agent, and each
//! agent names its own key: Claude's adapter uses `claudeCode`, our Codex agent `codex`, and
//! Antigravity's `agy acp` is expected to use `antigravity` (its shape was not recorded when
//! this table was written, so a different key there falls back to the tool's kind and
//! title). Everything that reads a tool's name, the log normalizer and the permission policy
//! alike, goes through this one table.

use serde_json::{Map, Value};

/// The `_meta` keys that may hold `{"toolName": ...}`, one per provider.
pub const TOOL_NAME_META_KEYS: &[&str] = &["claudeCode", "codex", "antigravity"];

/// The agent's own name for the tool, from the `_meta` of a tool call or an update of it.
pub fn tool_name_in_meta(meta: &Map<String, Value>) -> Option<String> {
    TOOL_NAME_META_KEYS
        .iter()
        .find_map(|key| meta.get(*key)?.get("toolName")?.as_str().map(str::to_owned))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn each_providers_key_names_the_tool() {
        for key in TOOL_NAME_META_KEYS {
            let meta = json!({ *key: {"toolName": "Bash"} });
            assert_eq!(
                tool_name_in_meta(meta.as_object().unwrap()).as_deref(),
                Some("Bash"),
                "{key}"
            );
        }
        let other = json!({"unknown": {"toolName": "Bash"}});
        assert_eq!(tool_name_in_meta(other.as_object().unwrap()), None);
    }
}
