//! Redaction of a recorded line, applied when the line is written, so a fixture never holds
//! what it must not. Known strings (the home directory, the workspace, the user and host
//! names, the connection secret) are replaced first; then patterns: access tokens, bearer
//! credentials, email addresses, timestamps, and ids. Ids become placeholders that stay the
//! same within one recording, so a replay can still match a reply to its request. A known
//! string split over several pieces of streamed text is joined first (see `deltas`).

use std::collections::HashMap;
use std::path::Path;

use super::deltas::Deltas;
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
        match std::env::var(crate::file_store::session_secret::SECRET_ENV) {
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

    /// Every string that is replaced as it is: secrets, paths, and names.
    fn known(&self) -> impl Iterator<Item = &str> {
        self.secrets
            .iter()
            .map(String::as_str)
            .chain(self.paths.iter().map(|(p, _)| p.as_str()))
            .chain(self.words.iter().map(|(w, _)| w.as_str()))
    }

    /// Whether `text` holds a known string.
    fn hides(&self, text: &str) -> bool {
        self.known().any(|known| text.contains(known))
    }

    /// Whether `text` ends with the start of a known string, which the next piece of a
    /// stream may complete.
    fn starts(&self, text: &str) -> bool {
        let text = text.as_bytes();
        self.known().any(|known| {
            let known = known.as_bytes();
            (1..known.len()).any(|n| text.ends_with(&known[..n]))
        })
    }
}

pub struct Redactor {
    redactions: Redactions,
    ids: HashMap<String, String>,
    deltas: Deltas,
}

impl Redactor {
    pub fn new(redactions: Redactions) -> Self {
        Self {
            redactions,
            ids: HashMap::new(),
            deltas: Deltas::default(),
        }
    }

    /// Take one line in `direction` and return the redacted lines that are ready to be
    /// written, in order. A piece of streamed text may be held back until the next line
    /// (see `deltas`); `finish` releases what is still held.
    pub fn push(&mut self, direction: &'static str, line: &str) -> Vec<(&'static str, String)> {
        let r = &self.redactions;
        let ready = self
            .deltas
            .push(direction, line, |t| r.hides(t), |t| r.starts(t));
        self.redact_all(ready)
    }

    /// The redacted lines still held back.
    pub fn finish(&mut self) -> Vec<(&'static str, String)> {
        let r = &self.redactions;
        let ready = self.deltas.release(|t| r.hides(t));
        self.redact_all(ready)
    }

    fn redact_all(&mut self, lines: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
        lines
            .into_iter()
            .map(|(direction, line)| (direction, self.redact_line(&line)))
            .collect()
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
