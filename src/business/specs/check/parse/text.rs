//! Line-level text rules of a draft: HTML comments and image-only paragraphs.

/// Removes HTML comments from a line; `open` carries a comment across lines. A `<!--` inside an
/// inline code span does not start a comment.
pub(super) fn without_comments(line: &str, open: &mut bool) -> String {
    let mut out = String::new();
    let mut rest = line;
    loop {
        if *open {
            match rest.find("-->") {
                Some(at) => {
                    rest = &rest[at + 3..];
                    *open = false;
                }
                None => return out,
            }
            continue;
        }
        let (plain, code) = split_at_comment(rest);
        out.push_str(&rest[..plain]);
        match code {
            Some(next) => {
                rest = &rest[next..];
                *open = true;
            }
            None => return out,
        }
    }
}

/// How much of `text` is free of comments, and where the text after the next comment starts.
pub(super) fn split_at_comment(text: &str) -> (usize, Option<usize>) {
    let mut i = 0;
    while i < text.len() {
        let tail = &text[i..];
        if tail.starts_with("<!--") {
            return (i, Some(i + 4));
        }
        if tail.starts_with('`') {
            let n = tail.chars().take_while(|c| *c == '`').count();
            // A code span ends at the next run of exactly as many backticks, on the same line.
            let mut at = n;
            let mut close = None;
            while let Some(found) = tail[at..].find('`') {
                let pos = at + found;
                let run = tail[pos..].chars().take_while(|c| *c == '`').count();
                if run == n {
                    close = Some(pos + n);
                    break;
                }
                at = pos + run;
            }
            i += close.unwrap_or(n);
        } else {
            i += tail.chars().next().map_or(1, char::len_utf8);
        }
    }
    (text.len(), None)
}

/// Whether the text is only `![alt](url)` images and whitespace.
pub(super) fn only_images(text: &str) -> bool {
    let mut rest = text;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return true;
        }
        let Some(after) = rest.strip_prefix("![") else {
            return false;
        };
        let Some(alt_end) = after.find("](") else {
            return false;
        };
        let Some(url_end) = after[alt_end + 2..].find(')') else {
            return false;
        };
        rest = &after[alt_end + 2 + url_end + 1..];
    }
}
