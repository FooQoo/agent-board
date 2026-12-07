//! Reads a current-spec draft: the front matter's `source_commit`, and the body split into
//! items (list items and paragraphs) with the line each starts on.

use crate::error::CliError;

/// Headings whose items are not statements about the code.
const RELATED_HEADINGS: [&str; 3] = ["関連情報", "Related", "Related information"];

/// One list item or paragraph of the draft body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Item {
    /// The line the item starts on, counting the front matter lines (1-based).
    pub line: usize,
    /// The item's lines joined with `\n`, without the list marker.
    pub text: String,
}

pub(super) struct Draft {
    pub source_commit: Option<String>,
    pub items: Vec<Item>,
}

pub(super) fn parse(text: &str) -> Result<Draft, CliError> {
    let lines: Vec<&str> = text.lines().collect();
    let (source_commit, body_start) = front_matter(&lines)?;
    Ok(Draft {
        source_commit,
        items: items(&lines, body_start),
    })
}

fn front_matter(lines: &[&str]) -> Result<(Option<String>, usize), CliError> {
    if lines.first().map(|l| l.trim_end()) != Some("---") {
        return Ok((None, 0));
    }
    let Some(close) = lines[1..].iter().position(|l| l.trim_end() == "---") else {
        return Err(CliError::SpecDraftInvalid {
            reason: "The front matter starts with --- but is never closed with ---.".into(),
        });
    };
    let source_commit = lines[1..=close].iter().find_map(|l| {
        let value = l.strip_prefix("source_commit:")?.trim();
        let value = value.trim_matches(|c| c == '"' || c == '\'').trim();
        (!value.is_empty()).then(|| value.to_owned())
    });
    Ok((source_commit, close + 2))
}

fn indent_of(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ' || *c == '\t').count()
}

/// The fence a line opens or closes: its character and length.
fn fence_of(line: &str) -> Option<(char, usize)> {
    let t = line.trim_start();
    let c = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = t.chars().take_while(|x| *x == c).count();
    (n >= 3).then_some((c, n))
}

fn heading_of(line: &str) -> Option<(usize, &str)> {
    if indent_of(line) > 3 {
        return None;
    }
    let t = line.trim_start();
    let level = t.chars().take_while(|c| *c == '#').count();
    let rest = &t[level..];
    ((1..=6).contains(&level)
        && (rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t')))
    .then(|| (level, rest.trim().trim_end_matches('#').trim()))
}

/// The text after a list marker (`-`, `*`, `+`, `1.`, `1)`) and its indentation.
fn list_marker(line: &str) -> Option<(usize, &str)> {
    let indent = indent_of(line);
    let t = line.trim_start();
    let after = if let Some(rest) = t.strip_prefix(['-', '*', '+']) {
        rest
    } else {
        let digits = t.chars().take_while(char::is_ascii_digit).count();
        let rest = &t[digits..];
        if digits == 0 {
            return None;
        }
        rest.strip_prefix(['.', ')'])?
    };
    (after.starts_with(' ') || after.starts_with('\t')).then(|| (indent, after.trim()))
}

fn thematic_break(line: &str) -> bool {
    let t: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    t.len() >= 3
        && indent_of(line) <= 3
        && ["-", "*", "_"]
            .iter()
            .any(|m| t.chars().all(|c| m.starts_with(c)))
}

/// Removes HTML comments from a line; `open` carries a comment across lines.
fn without_comments(line: &str, open: &mut bool) -> String {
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
        } else {
            match rest.find("<!--") {
                Some(at) => {
                    out.push_str(&rest[..at]);
                    rest = &rest[at + 4..];
                    *open = true;
                }
                None => {
                    out.push_str(rest);
                    return out;
                }
            }
        }
    }
}

fn only_images(text: &str) -> bool {
    text.lines().all(|l| {
        let l = l.trim();
        l.starts_with("![") && l.ends_with(')')
    })
}

struct Current {
    line: usize,
    lines: Vec<String>,
    /// The indentation of the list marker; `None` for a paragraph.
    list_indent: Option<usize>,
    after_blank: bool,
}

#[derive(Default)]
struct Splitter {
    items: Vec<Item>,
    current: Option<Current>,
    /// The level of the related-information heading whose section is being skipped.
    skip_level: Option<usize>,
}

impl Splitter {
    fn flush(&mut self) {
        let Some(current) = self.current.take() else {
            return;
        };
        let text = current.lines.join("\n");
        if self.skip_level.is_some()
            || text.trim().is_empty()
            || (current.list_indent.is_none() && only_images(&text))
        {
            return;
        }
        self.items.push(Item {
            line: current.line,
            text,
        });
    }

    fn heading(&mut self, level: usize, text: &str) {
        self.flush();
        if self.skip_level.is_some_and(|skip| level <= skip) {
            self.skip_level = None;
        }
        if self.skip_level.is_none() && RELATED_HEADINGS.contains(&text) {
            self.skip_level = Some(level);
        }
    }

    fn start(&mut self, line: usize, text: &str, list_indent: Option<usize>) {
        self.flush();
        self.current = Some(Current {
            line,
            lines: vec![text.to_owned()],
            list_indent,
            after_blank: false,
        });
    }

    fn text_line(&mut self, number: usize, line: &str) {
        match &mut self.current {
            Some(cur) if !cur.after_blank => cur.lines.push(line.trim().to_owned()),
            Some(cur) if cur.list_indent.is_some_and(|i| indent_of(line) > i) => {
                cur.lines.push(line.trim().to_owned());
                cur.after_blank = false;
            }
            _ => self.start(number, line.trim(), None),
        }
    }

    fn blank(&mut self) {
        match &mut self.current {
            Some(cur) if cur.list_indent.is_some() => cur.after_blank = true,
            _ => self.flush(),
        }
    }
}

fn items(lines: &[&str], from: usize) -> Vec<Item> {
    let mut split = Splitter::default();
    let mut fence: Option<(char, usize)> = None;
    let mut comment = false;
    for (index, raw) in lines.iter().enumerate().skip(from) {
        let number = index + 1;
        if let Some((c, n)) = fence {
            if fence_of(raw).is_some_and(|(c2, n2)| c2 == c && n2 >= n)
                && raw.trim_start().trim_start_matches(c).trim().is_empty()
            {
                fence = None;
            }
            continue;
        }
        let line = without_comments(raw, &mut comment);
        if line.trim().is_empty() {
            // A comment alone on its lines separates nothing and adds nothing.
            if raw.trim().is_empty() {
                split.blank();
            }
            continue;
        }
        if let Some(opened) = fence_of(&line) {
            split.flush();
            fence = Some(opened);
        } else if let Some((level, text)) = heading_of(&line) {
            split.heading(level, text);
        } else if thematic_break(&line) {
            split.flush();
        } else if let Some((indent, text)) = list_marker(&line) {
            split.start(number, text, Some(indent));
        } else {
            split.text_line(number, &line);
        }
    }
    split.flush();
    split.items
}

#[cfg(test)]
mod tests;
