//! The language of the text an AI agent writes onto the board. When the settings save a
//! language, new agent text in the other language is refused before anything is written, so the
//! agent can rewrite it and retry. The check is a line-by-line heuristic: it never judges the
//! text as a whole, and it skips code, URLs, paths, quotes, and YAML keys.

use std::collections::HashSet;
use std::path::Path;

use crate::error::CliError;
use crate::business::store::history_language::HistoryLanguage;

/// The longest part of an offending line shown in the error.
const SHOWN_CHARS: usize = 80;

/// The sentence that tells a session the board starts which language its board content is in,
/// or `None` when no language is saved. Read when a prompt is built, so a resume after a change
/// of the setting uses the new language.
pub fn instruction(shared: &Path) -> Option<String> {
    let name = match HistoryLanguage::saved(shared)? {
        HistoryLanguage::Japanese => "Japanese",
        HistoryLanguage::English => "English",
    };
    Some(format!(
        "Write everything you put on the board (titles, bodies, acceptance conditions, epics, \
         questions and choices, history reasons, and results) in {name}, the language saved in \
         the board's settings; your chat replies keep following the user's language."
    ))
}

/// `brief` with the language sentence added at its end, or `brief` as it is when no language
/// is saved.
pub fn with_instruction(shared: &Path, brief: String) -> String {
    match instruction(shared) {
        Some(sentence) => format!("{}\n\n{sentence}\n", brief.trim_end()),
        None => brief,
    }
}

/// Refuse a title, a reason, a question, a label, or a summary that is not in the saved
/// language. Passes when no language is saved.
pub fn ensure(shared: &Path, texts: &[&str]) -> Result<(), CliError> {
    ensure_document(shared, texts.iter().copied(), None)
}

/// Refuse a TASK.md or EPIC.md text whose new lines (those not in `previous`) are not in the
/// saved language. Passes when no language is saved.
pub fn ensure_document<'a>(
    shared: &Path,
    texts: impl IntoIterator<Item = &'a str>,
    previous: Option<&str>,
) -> Result<(), CliError> {
    let Some(language) = HistoryLanguage::saved(shared) else {
        return Ok(());
    };
    for text in texts {
        if let Some(line) = mismatch(language, text, previous) {
            return Err(CliError::ContentLanguageMismatch {
                language: match language {
                    HistoryLanguage::Japanese => "ja",
                    HistoryLanguage::English => "en",
                },
                line,
            });
        }
    }
    Ok(())
}

/// The first new line of `text` that is not in `language`, shortened, or `None`.
pub fn mismatch(language: HistoryLanguage, text: &str, previous: Option<&str>) -> Option<String> {
    let known: HashSet<&str> = previous
        .map(|old| old.lines().map(str::trim).collect())
        .unwrap_or_default();
    let mut fence: Option<&str> = None;
    let mut frontmatter = text.lines().next().is_some_and(|l| l.trim() == "---");
    let mut history = false;
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if frontmatter {
            if index > 0 && line == "---" {
                frontmatter = false;
                continue;
            }
            if index == 0 {
                continue;
            }
            if !raw.starts_with([' ', '\t', '-']) && !line.is_empty() {
                history = line.starts_with("history:");
            }
            if history || known.contains(line) {
                continue;
            }
            if !fits(language, &unwrap_value(line)) {
                return Some(shorten(line));
            }
            continue;
        }
        if let Some(marker) = fence {
            if line.starts_with(marker) {
                fence = None;
            }
            continue;
        }
        if let Some(marker) = ["```", "~~~"].into_iter().find(|m| line.starts_with(m)) {
            fence = Some(marker);
            continue;
        }
        // Quotes and table rows (often headers and identifiers) are not judged.
        if line.starts_with('>') || line.starts_with('|') || known.contains(line) {
            continue;
        }
        if !fits(language, &line_text(line)) {
            return Some(shorten(line));
        }
    }
    None
}

fn shorten(line: &str) -> String {
    if line.chars().count() > SHOWN_CHARS {
        format!("{}…", line.chars().take(SHOWN_CHARS).collect::<String>())
    } else {
        line.to_string()
    }
}

/// A YAML line without its keys (`- id:`, `text:`) and without the quotes around its value.
fn unwrap_value(line: &str) -> String {
    let mut rest = line;
    loop {
        let trimmed = rest.trim_start().trim_start_matches("- ");
        match trimmed.split_once(':') {
            Some((key, value))
                if !key.is_empty()
                    && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && (value.is_empty() || value.starts_with(' ')) =>
            {
                rest = value;
            }
            _ => {
                rest = trimmed;
                break;
            }
        }
    }
    let value = rest.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = value
            .strip_prefix(quote)
            .and_then(|v| v.strip_suffix(quote))
        {
            return line_text(inner);
        }
    }
    line_text(value)
}

/// The prose of one line: inline code, quoted passages, URLs, and paths removed.
fn line_text(line: &str) -> String {
    let mut kept = String::new();
    let mut close: Option<char> = None;
    for c in line.chars() {
        if let Some(end) = close {
            if c == end {
                close = None;
            }
            continue;
        }
        match c {
            '`' => close = Some('`'),
            '「' => close = Some('」'),
            '『' => close = Some('』'),
            '“' => close = Some('”'),
            '"' => close = Some('"'),
            _ => kept.push(c),
        }
    }
    kept.split_whitespace()
        .filter(|token| !is_url_or_path(token))
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_url_or_path(token: &str) -> bool {
    let token = token.trim_matches(|c: char| "()[]<>,;:!?'\"".contains(c));
    const EXTENSIONS: [&str; 14] = [
        "rs", "md", "json", "toml", "ts", "tsx", "js", "mjs", "css", "html", "yml", "yaml", "sh",
        "lock",
    ];
    token.contains("://")
        || token.contains('/')
        || token.starts_with('~')
        || token
            .rsplit_once('.')
            .is_some_and(|(stem, ext)| !stem.is_empty() && EXTENSIONS.contains(&ext))
}

fn is_japanese(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}')
}

/// Whether the prose of a line is in `language`. A Japanese board refuses a line with no
/// Japanese character and at least three lowercase English words; capitalized words (names such
/// as Claude Code) do not count. An English board refuses a line whose Japanese characters are at
/// least four and outweigh its Latin letters, so a label or name in a sentence passes.
fn fits(language: HistoryLanguage, prose: &str) -> bool {
    match language {
        HistoryLanguage::English => {
            let japanese = prose.chars().filter(|c| is_japanese(*c)).count();
            let latin = prose.chars().filter(|c| c.is_ascii_alphabetic()).count();
            japanese < 4 || japanese * 3 < latin
        }
        HistoryLanguage::Japanese => prose.chars().any(is_japanese) || common_words(prose) < 3,
    }
}

/// How many tokens are lowercase Latin-letter words. Capitalized words (names, the first word of
/// a sentence) and identifiers with digits or underscores are not counted.
fn common_words(prose: &str) -> usize {
    prose
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|t| {
            t.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && t.chars()
                    .all(|c| c.is_ascii_alphabetic() || c == '\'' || c == '-')
        })
        .count()
}

#[cfg(test)]
mod tests;
