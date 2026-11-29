//! The key of a Claude Code session in the files the hook keeps for it: a hash of the session's
//! own ID, never the ID itself.

use sha2::{Digest, Sha256};

/// The key of a Claude Code session whose own ID is `session_id`.
pub(crate) fn claude_key(session_id: &str) -> String {
    key_of("claude", session_id)
}

/// `<source>:<first 16 hex digits of the SHA-256 of the value>`.
fn key_of(source: &str, value: &str) -> String {
    let digest = Sha256::digest(value.as_bytes());
    let hex: String = digest
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{source}:{hex}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_stable_and_does_not_contain_the_id() {
        let key = claude_key("very-secret-session");
        assert_eq!(key, claude_key("very-secret-session"));
        assert!(key.starts_with("claude:"));
        assert!(!key.contains("secret"));
        assert_ne!(key, claude_key("another-session"));
    }
}
