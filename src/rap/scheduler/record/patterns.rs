//! The patterns a recorded line is searched for: access tokens, email addresses, timestamps,
//! and ids. Each matcher looks at one byte offset and says how many bytes it covers and what
//! replaces them; `rewrite` applies them over a whole line.

use std::collections::HashMap;

const TOKEN_PREFIXES: [&str; 9] = [
    "gho_",
    "ghp_",
    "ghs_",
    "ghu_",
    "ghr_",
    "github_pat_",
    "sk-",
    "xoxb-",
    "AKIA",
];

/// Rewrite `text`: at each byte offset `matcher` may return how many bytes to replace and
/// with what; otherwise the byte is kept. Only ASCII patterns match, so UTF-8 stays whole.
pub(super) fn rewrite(
    text: &str,
    mut matcher: impl FnMut(&[u8], usize) -> Option<(usize, String)>,
) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match matcher(bytes, at) {
            Some((used, replacement)) => {
                out.extend_from_slice(replacement.as_bytes());
                at += used.max(1);
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

fn word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn before_is_boundary(bytes: &[u8], at: usize) -> bool {
    at == 0 || !word_byte(bytes[at - 1])
}

fn run(bytes: &[u8], from: usize, allowed: impl Fn(u8) -> bool) -> usize {
    bytes[from..].iter().take_while(|b| allowed(**b)).count()
}

/// An access token (a known prefix and a long run) or a bearer credential.
pub(super) fn token(bytes: &[u8], at: usize) -> Option<(usize, String)> {
    if !before_is_boundary(bytes, at) {
        return None;
    }
    let rest = &bytes[at..];
    for prefix in TOKEN_PREFIXES {
        if rest.starts_with(prefix.as_bytes()) {
            let body = run(bytes, at + prefix.len(), |b| {
                b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
            });
            if body >= 8 {
                return Some((prefix.len() + body, "<REDACTED>".to_owned()));
            }
        }
    }
    if rest.len() > 7 && rest[..7].eq_ignore_ascii_case(b"bearer ") {
        let body = run(bytes, at + 7, |b| {
            b.is_ascii_alphanumeric() || b"._~+/=-".contains(&b)
        });
        if body > 0 {
            return Some((7 + body, "<REDACTED>".to_owned()));
        }
    }
    None
}

fn email_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"._%+-".contains(&b)
}

/// An email address: found at its `@`, which the local part before it must touch. The part
/// before was already written to the output, so the match starts at the local part by
/// looking ahead from its first byte.
pub(super) fn email(bytes: &[u8], at: usize) -> Option<(usize, String)> {
    if !before_is_boundary(bytes, at) || !email_byte(bytes[at]) {
        return None;
    }
    let local = run(bytes, at, email_byte);
    if bytes.get(at + local) != Some(&b'@') {
        return None;
    }
    let domain_start = at + local + 1;
    let mut domain = run(bytes, domain_start, |b| {
        b.is_ascii_alphanumeric() || b == b'.' || b == b'-'
    });
    while domain > 0 && bytes[domain_start + domain - 1] == b'.' {
        domain -= 1;
    }
    let name = &bytes[domain_start..domain_start + domain];
    let dots = name.iter().filter(|b| **b == b'.').count();
    let tail = name.rsplit(|b| *b == b'.').next().unwrap_or_default();
    (dots > 0 && tail.len() >= 2).then(|| (local + 1 + domain, "<EMAIL>".to_owned()))
}

fn digits_at(bytes: &[u8], at: usize, count: usize) -> bool {
    bytes
        .get(at..at + count)
        .is_some_and(|s| s.iter().all(u8::is_ascii_digit))
}

/// An ISO 8601 timestamp, `2026-11-30T09:59:45.123Z` or with an offset, or the file-name form
/// `2026-11-30T09-59-45`.
pub(super) fn timestamp(bytes: &[u8], at: usize) -> Option<(usize, String)> {
    let date = digits_at(bytes, at, 4)
        && bytes.get(at + 4) == Some(&b'-')
        && digits_at(bytes, at + 5, 2)
        && bytes.get(at + 7) == Some(&b'-')
        && digits_at(bytes, at + 8, 2)
        && matches!(bytes.get(at + 10), Some(b'T' | b' '))
        && digits_at(bytes, at + 11, 2);
    let clock = bytes.get(at + 13).copied();
    if !date || !before_is_boundary(bytes, at) || !matches!(clock, Some(b':' | b'-')) {
        return None;
    }
    let sep = clock.unwrap_or(b':');
    if !digits_at(bytes, at + 14, 2) {
        return None;
    }
    let mut end = at + 16;
    if bytes.get(end) == Some(&sep) && digits_at(bytes, end + 1, 2) {
        end += 3;
        if bytes.get(end) == Some(&b'.') {
            end += 1 + run(bytes, end + 1, |b| b.is_ascii_digit());
        }
    }
    if bytes.get(end) == Some(&b'Z') {
        end += 1;
    } else if sep == b':'
        && matches!(bytes.get(end), Some(b'+' | b'-'))
        && digits_at(bytes, end + 1, 2)
        && bytes.get(end + 3) == Some(&b':')
        && digits_at(bytes, end + 4, 2)
    {
        end += 6;
    }
    Some((end - at, "<TIMESTAMP>".to_owned()))
}

/// A number under a key that holds a point in time (`startedAt`, `reset_at`, `timestamp`).
pub(super) fn epoch(bytes: &[u8], at: usize) -> Option<(usize, String)> {
    if bytes[at] != b'"' {
        return None;
    }
    let key_len = run(bytes, at + 1, |b| b.is_ascii_alphanumeric() || b == b'_');
    let key = std::str::from_utf8(&bytes[at + 1..at + 1 + key_len]).ok()?;
    let timed =
        key.ends_with("At") || key.ends_with("AtMs") || key.ends_with("_at") || key == "timestamp";
    let value = at + key_len + 3;
    if !timed || bytes.get(at + key_len + 1..value) != Some(b"\":") {
        return None;
    }
    let size = run(bytes, value, |b| b.is_ascii_digit() || b == b'.');
    (size >= 9).then(|| (key_len + 3 + size, format!("\"{key}\":0")))
}

/// A UUID, replaced by a placeholder that is the same each time the id appears: the id of a
/// session or thread (named by the key before it) is `<SESSION-n>`, any other `<ID-n>`.
pub(super) fn uuid(
    bytes: &[u8],
    at: usize,
    ids: &mut HashMap<String, String>,
) -> Option<(usize, String)> {
    const GROUPS: [usize; 5] = [8, 4, 4, 4, 12];
    if !before_is_boundary(bytes, at) {
        return None;
    }
    let mut end = at;
    for (i, size) in GROUPS.iter().enumerate() {
        if i > 0 {
            if bytes.get(end) != Some(&b'-') {
                return None;
            }
            end += 1;
        }
        let part = bytes.get(end..end + size)?;
        if !part.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        end += size;
    }
    if bytes.get(end).is_some_and(|b| word_byte(*b)) {
        return None;
    }
    let id = String::from_utf8_lossy(&bytes[at..end]).into_owned();
    if let Some(known) = ids.get(&id) {
        return Some((end - at, known.clone()));
    }
    let near = String::from_utf8_lossy(&bytes[at.saturating_sub(24)..at]).to_ascii_lowercase();
    let key = near
        .trim_end_matches(['"', ':'])
        .rsplit('"')
        .next()
        .unwrap_or_default();
    let kind = if key.contains("session")
        || key.contains("thread")
        || near.ends_with("\"thread\":{\"id\":\"")
    {
        "SESSION"
    } else {
        "ID"
    };
    let number = ids
        .values()
        .filter(|v| v.starts_with(&format!("<{kind}-")))
        .count()
        + 1;
    let placeholder = format!("<{kind}-{number}>");
    ids.insert(id, placeholder.clone());
    Some((end - at, placeholder))
}
