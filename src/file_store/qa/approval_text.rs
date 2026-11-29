//! The words of an approval request that a person reads when deciding. The chat controls them
//! (its folder, its session), so they are bounded and stripped of what could disguise them.

/// The most characters of one value shown at approval time.
pub const MAX_SHOWN: usize = 200;

/// Whether `c` cannot be shown safely: a control character, a line or paragraph separator, or
/// an invisible format character (Unicode category Cf: bidirectional overrides, zero-width
/// characters, joiners, tags, and the like).
pub fn is_unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00AD}'
                | '\u{0600}'..='\u{0605}'
                | '\u{061C}'
                | '\u{06DD}'
                | '\u{070F}'
                | '\u{0890}'..='\u{0891}'
                | '\u{08E2}'
                | '\u{180E}'
                | '\u{2000}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{FEFF}'
                | '\u{FFF9}'..='\u{FFFB}'
                | '\u{110BD}'
                | '\u{110CD}'
                | '\u{13430}'..='\u{1343F}'
                | '\u{1BCA0}'..='\u{1BCA3}'
                | '\u{1D173}'..='\u{1D17A}'
                | '\u{E0001}'
                | '\u{E0020}'..='\u{E007F}'
        )
}

/// Whether `text` is one bounded line without an unsafe character.
pub fn is_safe_line(text: &str) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= MAX_SHOWN
        && !text.chars().any(is_unsafe_char)
}

/// `text` without unsafe characters, cut to at most [`MAX_SHOWN`] characters. A long value
/// keeps its end when `keep_tail` (a folder path is told apart by its last folders, with a
/// leading ellipsis) and its start otherwise (with a trailing ellipsis).
pub fn clip(text: &str, keep_tail: bool) -> String {
    let clean: Vec<char> = text.chars().filter(|c| !is_unsafe_char(*c)).collect();
    if clean.len() <= MAX_SHOWN {
        return clean.into_iter().collect();
    }
    if keep_tail {
        let tail: String = clean[clean.len() - (MAX_SHOWN - 1)..].iter().collect();
        format!("\u{2026}{tail}")
    } else {
        let head: String = clean[..MAX_SHOWN - 1].iter().collect();
        format!("{head}\u{2026}")
    }
}

/// `text` as a Markdown code span: backticks are removed, and the characters HTML reads are
/// replaced by their full-width look-alikes, so no link, image, or tag can form around it.
pub fn code_span(text: &str, keep_tail: bool) -> String {
    let inner: String = clip(text, keep_tail)
        .chars()
        .filter(|c| *c != '`')
        .map(|c| match c {
            '<' => '\u{FF1C}',
            '>' => '\u{FF1E}',
            '&' => '\u{FF06}',
            other => other,
        })
        .collect();
    format!("`{inner}`")
}
