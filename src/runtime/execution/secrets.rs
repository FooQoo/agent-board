//! Hiding secrets in text the board hands on from a run log: the connection secret of this
//! process, access tokens with a known prefix, and bearer credentials.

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

/// `text` with the secrets a run log may hold replaced by `<REDACTED>`: the connection secret of
/// this process and the access tokens and bearer credentials the patterns find. Paths, names,
/// timestamps, and ids stay, since the reader is an agent that needs them.
pub fn hide_secrets(text: &str) -> String {
    let mut text = text.to_owned();
    if let Ok(secret) = std::env::var(crate::business::store::session_secret::SECRET_ENV)
        && secret.len() >= 8
    {
        text = text.replace(secret.as_str(), "<REDACTED>");
    }
    rewrite(&text, token)
}

/// Rewrite `text`: at each byte offset `matcher` may return how many bytes to replace and
/// with what; otherwise the byte is kept. Only ASCII patterns match, so UTF-8 stays whole.
fn rewrite(text: &str, mut matcher: impl FnMut(&[u8], usize) -> Option<(usize, String)>) -> String {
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
fn token(bytes: &[u8], at: usize) -> Option<(usize, String)> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_and_bearer_credentials_are_hidden() {
        assert_eq!(
            hide_secrets(
                "gho_abcdefghijklmnop sk-ant-api03-abcdefgh ghp_short Authorization: Bearer abc.def-123 task-list-of-items"
            ),
            "<REDACTED> <REDACTED> ghp_short Authorization: <REDACTED> task-list-of-items"
        );
    }

    #[test]
    fn utf8_text_stays_whole() {
        assert_eq!(
            hide_secrets("日本語 gho_abcdefghijklmnop"),
            "日本語 <REDACTED>"
        );
    }
}
