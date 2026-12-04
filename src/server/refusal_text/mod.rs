//! The reasons the board refuses an operation with, in the board's saved language.
//!
//! The server builds its reasons in English, the language the `agboard` command and agents read.
//! A page of a board whose saved language is Japanese gets them in Japanese: the layer in
//! `api::finish::refusal_lang` rewrites the reason of an error answer through [`localize`]. Each entry of
//! the tables pairs an English sentence, with `{}` for a part that varies, with its Japanese
//! sentence, where `{0}`, `{1}`… take those parts in order. A reason no entry matches, such as the
//! output of git or a provider, is kept as it is.

use crate::foundation::lang::Lang;

mod error_patterns;
mod errors;
mod runs;

/// The tables, looked through in order: an exact sentence before a pattern that could also
/// match it.
const TABLES: &[&[(&str, &str)]] = &[errors::ENTRIES, error_patterns::ENTRIES, runs::ENTRIES];

/// Words that fill a part of a sentence, such as a field or a role name.
const WORDS: &[(&str, &str)] = &[
    ("name", "名前"),
    ("description", "説明"),
    ("tool", "ツール"),
    ("question", "質問"),
    ("request", "依頼"),
    ("execution", "実行"),
    ("planning", "計画"),
];

/// `reason` in `lang`. English, and a reason no entry matches, are returned unchanged.
pub(crate) fn localize(reason: &str, lang: Lang) -> String {
    match lang {
        Lang::En => reason.to_owned(),
        Lang::Ja => japanese(reason).unwrap_or_else(|| reason.to_owned()),
    }
}

/// The Japanese sentence for `reason`, when an entry matches it.
fn japanese(reason: &str) -> Option<String> {
    TABLES
        .iter()
        .flat_map(|table| table.iter())
        .find_map(|(en, ja)| {
            let parts = capture(en, reason)?;
            let mut text = (*ja).to_owned();
            for (i, part) in parts.iter().enumerate() {
                text = text.replace(&format!("{{{i}}}"), &part_in_japanese(part));
            }
            Some(text)
        })
}

/// A varying part in Japanese: a known word, a sentence of the tables, or itself.
fn part_in_japanese(part: &str) -> String {
    if let Some((_, ja)) = WORDS.iter().find(|(en, _)| *en == part) {
        return (*ja).to_owned();
    }
    japanese(part).unwrap_or_else(|| part.to_owned())
}

/// The parts of `text` that fill the `{}` of `template`, or `None` when it does not match.
fn capture<'a>(template: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let literals: Vec<&str> = template.split("{}").collect();
    let (first, rest) = literals.split_first()?;
    let Some((last, middle)) = rest.split_last() else {
        return (template == text).then(Vec::new);
    };
    let body = text.strip_prefix(first)?;
    if body.len() < last.len() {
        return None;
    }
    let body = body.strip_suffix(last)?;
    let mut parts = Vec::with_capacity(rest.len());
    let mut remaining = body;
    for literal in middle {
        let at = remaining.find(literal)?;
        parts.push(&remaining[..at]);
        remaining = &remaining[at + literal.len()..];
    }
    parts.push(remaining);
    Some(parts)
}

#[cfg(test)]
mod tests;
