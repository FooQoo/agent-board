use crate::business::store::frontmatter;

/// Hash the ordered condition IDs and texts in a valid acceptance list.
pub(in crate::business::store::ops) fn acceptance_digest(markdown: &[u8]) -> Option<String> {
    let parsed = frontmatter::parse(std::str::from_utf8(markdown).ok()?);
    if !parsed.defects.is_empty() {
        return None;
    }
    let conditions: Vec<_> = parsed
        .acceptance
        .iter()
        .map(|item| (&item.id, &item.text))
        .collect();
    let bytes = serde_json::to_vec(&conditions).expect("condition IDs and texts serialize to JSON");
    Some(content_digest(&bytes))
}

/// Digest the exact persisted Markdown bytes.
pub(in crate::business::store::ops) fn content_digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}
