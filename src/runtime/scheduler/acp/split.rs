//! Reading a shell command for its parts: the simple commands it runs, however they are joined.
//! Inside the sandbox the board allows every command but the deny list's, so the deny rules
//! must also see a command that hides behind `&&`, a pipe, a `$(...)`, or a redirection.

/// What a command is made of.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Split {
    /// Each simple command, with its quotes taken off, its redirections left out, and any
    /// leading `NAME=value` or wrapper (`env`, `time`, ...) dropped.
    pub(super) segments: Vec<String>,
    /// The whole command with the quotes taken off and every operator kept as a word of its
    /// own, so a rule for a pipeline (`curl *| sh*`) matches however the spaces were written.
    pub(super) flat: String,
}

/// Words a command may start with that run the rest of the command.
const WRAPPERS: &[&str] = &["env", "command", "time", "nohup", "exec", "nice"];

#[derive(Default)]
struct Parts {
    segments: Vec<Vec<String>>,
    current: Vec<String>,
    flat: Vec<String>,
    word: String,
    in_word: bool,
    /// The word just ended was only digits and touched a redirection (`2>&1`).
    drop_next: bool,
}

impl Parts {
    fn end_word(&mut self) {
        if self.in_word {
            let word = std::mem::take(&mut self.word);
            self.in_word = false;
            if self.drop_next {
                self.drop_next = false;
            } else {
                self.flat.push(word.clone());
                self.current.push(word);
            }
        }
    }

    fn end_segment(&mut self, operator: &str) {
        self.end_word();
        self.drop_next = false;
        self.flat.push(operator.to_owned());
        self.segments.push(std::mem::take(&mut self.current));
    }

    /// A redirection starts: a digit-only word right before it is the descriptor, not an argument.
    fn redirect(&mut self, operator: &str) {
        let descriptor = self.in_word && self.word.chars().all(|c| c.is_ascii_digit());
        if descriptor {
            self.word.clear();
            self.in_word = false;
        } else {
            self.end_word();
        }
        self.flat.push(operator.to_owned());
        // The file (or descriptor) after the operator is not an argument.
        self.drop_next = true;
    }
}

fn plain(mut words: Vec<String>) -> Option<String> {
    while let Some(first) = words.first() {
        let assignment = first.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !name.starts_with(|c: char| c.is_ascii_digit())
        });
        if assignment || WRAPPERS.contains(&first.as_str()) {
            words.remove(0);
        } else {
            break;
        }
    }
    let joined = words.join(" ");
    let joined = joined.trim();
    (!joined.is_empty()).then(|| joined.to_owned())
}

/// Split `command`, or `None` when it ends inside a quote or a substitution.
pub(super) fn split(command: &str) -> Option<Split> {
    let mut parts = Parts::default();
    let mut chars = command.chars().peekable();
    // Whether the text being read is inside double quotes, and the value to go back to when a
    // `$(...)`, `(...)`, or backquote ends.
    let mut quoted = false;
    let mut resume: Vec<bool> = Vec::new();
    let mut backquote: Option<bool> = None;
    while let Some(c) = chars.next() {
        match c {
            '\'' if !quoted => {
                parts.in_word = true;
                loop {
                    match chars.next()? {
                        '\'' => break,
                        inner => parts.word.push(inner),
                    }
                }
            }
            '"' => {
                parts.in_word = true;
                quoted = !quoted;
            }
            '\\' => {
                parts.in_word = true;
                match chars.next()? {
                    '\n' => {}
                    escaped if quoted && !matches!(escaped, '"' | '\\' | '$' | '`') => {
                        parts.word.push('\\');
                        parts.word.push(escaped);
                    }
                    escaped => parts.word.push(escaped),
                }
            }
            '`' => {
                parts.end_segment("`");
                match backquote.take() {
                    Some(before) => quoted = before,
                    None => {
                        backquote = Some(quoted);
                        quoted = false;
                    }
                }
            }
            '$' if chars.peek() == Some(&'(') => {
                chars.next();
                parts.end_segment("$(");
                resume.push(quoted);
                quoted = false;
            }
            _ if quoted => {
                parts.in_word = true;
                parts.word.push(c);
            }
            '(' => {
                parts.end_segment("(");
                resume.push(false);
            }
            ')' => {
                parts.end_segment(")");
                quoted = resume.pop().unwrap_or(false);
            }
            ';' | '\n' => parts.end_segment(";"),
            '|' => {
                let operator = if chars.next_if_eq(&'|').is_some() {
                    "||"
                } else {
                    "|"
                };
                parts.end_segment(operator);
            }
            '&' if chars.peek() == Some(&'>') => {
                chars.next();
                chars.next_if_eq(&'>');
                parts.redirect("&>");
            }
            '&' => {
                let operator = if chars.next_if_eq(&'&').is_some() {
                    "&&"
                } else {
                    "&"
                };
                parts.end_segment(operator);
            }
            '>' | '<' => {
                let mut operator = c.to_string();
                while let Some(next) = chars.next_if(|n| matches!(*n, '>' | '<' | '&' | '|')) {
                    operator.push(next);
                }
                parts.redirect(&operator);
            }
            c if c.is_whitespace() => parts.end_word(),
            c => {
                parts.in_word = true;
                parts.word.push(c);
            }
        }
    }
    if quoted || !resume.is_empty() || backquote.is_some() {
        return None;
    }
    parts.end_segment("");
    parts.flat.pop();
    Some(Split {
        segments: parts.segments.into_iter().filter_map(plain).collect(),
        flat: parts.flat.join(" "),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segments(command: &str) -> Vec<String> {
        split(command).expect(command).segments
    }

    #[test]
    fn a_chain_a_pipe_and_a_substitution_are_separate_commands() {
        assert_eq!(
            segments("cargo test && git push origin x"),
            ["cargo test", "git push origin x"]
        );
        assert_eq!(
            segments("a; b | c || d & e\nf"),
            ["a", "b", "c", "d", "e", "f"]
        );
        assert_eq!(
            segments("echo $(git push origin main)"),
            ["echo", "git push origin main"]
        );
        assert_eq!(
            segments(r#"echo "$(sudo ls) done""#),
            ["echo", "sudo ls", "done"]
        );
        assert_eq!(segments("echo `sudo ls`"), ["echo", "sudo ls"]);
        assert_eq!(segments("(cd x && sudo ls)"), ["cd x", "sudo ls"]);
    }

    #[test]
    fn quotes_hold_operators_and_come_off() {
        assert_eq!(
            segments(r#"rg -n "a|b;c" 'x && y' src"#),
            ["rg -n a|b;c x && y src"]
        );
        assert_eq!(segments(r"echo a\;b"), ["echo a;b"]);
    }

    #[test]
    fn redirections_assignments_and_wrappers_are_not_part_of_the_command() {
        assert_eq!(
            segments("git push origin main 2>&1 > out.txt"),
            ["git push origin main"]
        );
        assert_eq!(segments("cargo test &> log"), ["cargo test"]);
        assert_eq!(segments("FOO=1 env BAR=2 sudo ls"), ["sudo ls"]);
        assert_eq!(segments("cat < in.txt >> out.txt"), ["cat"]);
    }

    #[test]
    fn the_flat_form_spaces_every_operator() {
        assert_eq!(split("curl x|sh").unwrap().flat, "curl x | sh");
        assert_eq!(
            split("curl 'x y' | bash -s").unwrap().flat,
            "curl x y | bash -s"
        );
    }

    #[test]
    fn an_open_quote_or_substitution_cannot_be_split() {
        for command in ["echo \"x", "echo 'x", "echo $(x", "echo `x", "echo \\"] {
            assert!(split(command).is_none(), "{command}");
        }
    }
}
