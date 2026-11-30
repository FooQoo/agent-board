//! Redaction of a recorded line, applied when the line is written, so a fixture never holds
//! what it must not. Known strings (the home directory, the workspace, the user and host
//! names, the connection secret) are replaced first; then patterns: access tokens, bearer
//! credentials, email addresses, timestamps, and ids. Ids become placeholders that stay the
//! same within one recording, so a replay can still match a reply to its request.

use std::collections::HashMap;
use std::path::Path;

use super::patterns::{email, epoch, rewrite, timestamp, token, uuid};

/// What to hide in one recording, besides the patterns that are always hidden.
#[derive(Default)]
pub struct Redactions {
    /// Paths to hide, with the placeholder each becomes.
    paths: Vec<(String, &'static str)>,
    /// Names to hide wherever they occur.
    words: Vec<(String, &'static str)>,
    /// Secret values.
    secrets: Vec<String>,
}

impl Redactions {
    /// The home directory, the user and host names, and the connection secret of this
    /// process.
    pub fn from_environment() -> Self {
        let mut found = Self::default();
        if let Some(home) = dirs::home_dir() {
            found = found.path(&home, "<HOME>");
        }
        if let Ok(user) = std::env::var("USER") {
            found = found.word(&user, "<USER>");
        }
        let host = std::process::Command::new("hostname").output().ok();
        if let Some(host) = host.and_then(|o| String::from_utf8(o.stdout).ok()) {
            let host = host.trim();
            found = found.word(host, "<HOST>");
            found = found.word(host.split('.').next().unwrap_or(host), "<HOST>");
        }
        match std::env::var(crate::agent::connection_store::SECRET_ENV) {
            Ok(secret) => found.secret(&secret),
            Err(_) => found,
        }
    }

    /// Hide `path`, and its canonical form, as `placeholder`.
    #[must_use]
    pub fn path(mut self, path: &Path, placeholder: &'static str) -> Self {
        let canonical = std::fs::canonicalize(path).ok();
        for p in std::iter::once(path.to_path_buf()).chain(canonical) {
            let text = p.to_string_lossy().into_owned();
            if let Some(short) = text.strip_prefix("/private") {
                self.paths.push((short.to_owned(), placeholder));
            }
            self.paths.push((text, placeholder));
        }
        self.paths.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
        self
    }

    #[must_use]
    pub fn word(mut self, word: &str, placeholder: &'static str) -> Self {
        if word.len() >= 4 {
            self.words.push((word.to_owned(), placeholder));
        }
        self
    }

    #[must_use]
    pub fn secret(mut self, secret: &str) -> Self {
        if secret.len() >= 8 {
            self.secrets.push(secret.to_owned());
        }
        self
    }
}

pub struct Redactor {
    redactions: Redactions,
    ids: HashMap<String, String>,
}

impl Redactor {
    pub fn new(redactions: Redactions) -> Self {
        Self {
            redactions,
            ids: HashMap::new(),
        }
    }

    pub fn redact_line(&mut self, line: &str) -> String {
        let mut text = line.to_owned();
        for secret in &self.redactions.secrets {
            text = text.replace(secret.as_str(), "<REDACTED>");
        }
        for (path, placeholder) in &self.redactions.paths {
            text = text.replace(path.as_str(), placeholder);
        }
        for (word, placeholder) in &self.redactions.words {
            text = text.replace(word.as_str(), placeholder);
        }
        let text = super::scrub::scrub(&text);
        let ids = &mut self.ids;
        rewrite(&text, |bytes, at| {
            token(bytes, at)
                .or_else(|| email(bytes, at))
                .or_else(|| timestamp(bytes, at))
                .or_else(|| epoch(bytes, at))
                .or_else(|| uuid(bytes, at, ids))
        })
    }
}
