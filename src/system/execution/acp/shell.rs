//! Reading a shell command the way the shell would, just far enough to judge it: its words,
//! with the quotes taken off, and whether it does more than run one command. A `|` inside
//! `"a|b"` is part of a word (a regular expression's alternative, say), not a pipe.

/// The words of `command`, or `None` when it chains, pipes, redirects or substitutes another
/// command, or ends inside a quote. Outside quotes that is any of `;`, `|`, `&`, `>`, `<`, a
/// backquote, `$(` or a line break; inside double quotes a backquote and `$(` still run a
/// command, so they count there too. Single quotes keep everything as it is.
pub(super) fn words(command: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_word = true;
                loop {
                    match chars.next()? {
                        '\'' => break,
                        inner => word.push(inner),
                    }
                }
            }
            '"' => {
                in_word = true;
                loop {
                    match chars.next()? {
                        '"' => break,
                        '`' => return None,
                        '$' if chars.peek() == Some(&'(') => return None,
                        '\\' => match chars.next()? {
                            escaped @ ('"' | '\\' | '$' | '`') => word.push(escaped),
                            '\n' => {}
                            other => {
                                word.push('\\');
                                word.push(other);
                            }
                        },
                        inner => word.push(inner),
                    }
                }
            }
            '\\' => {
                in_word = true;
                match chars.next()? {
                    '\n' => {}
                    escaped => word.push(escaped),
                }
            }
            ';' | '|' | '&' | '>' | '<' | '`' | '\n' => return None,
            '$' if chars.peek() == Some(&'(') => return None,
            c if c.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }
    if in_word {
        words.push(word);
    }
    Some(words)
}

/// The commands that only read or search, which an agent needs to find its way around a
/// repository. Each is allowed when `read_only_allowed` finds nothing in its arguments that
/// writes or runs something else.
pub(super) const READ_ONLY_COMMANDS: &[&str] = &[
    "rg", "grep", "ls", "cat", "head", "tail", "wc", "find", "sed -n",
];

/// Folders and files with credentials that a read-only command never needs to read.
const SECRET_PATHS: &[&str] = &[
    ".ssh",
    ".aws",
    ".gnupg",
    ".kube",
    ".netrc",
    ".docker/config.json",
];

/// The `find` actions that run a command or write a file.
const FIND_ACTIONS: &[&str] = &[
    "-exec", "-execdir", "-ok", "-okdir", "-delete", "-fprint", "-fprint0", "-fprintf", "-fls",
];

/// Whether `words` are one of the read-only commands, with no argument that writes, runs
/// another program, or reads a credential.
pub(super) fn read_only_allowed(words: &[String]) -> bool {
    let Some((program, args)) = words.split_first() else {
        return false;
    };
    if words
        .iter()
        .any(|word| SECRET_PATHS.iter().any(|secret| word.contains(secret)))
    {
        return false;
    }
    match program.as_str() {
        "grep" | "ls" | "cat" | "head" | "tail" | "wc" => true,
        // `--pre` runs a program on every file it searches.
        "rg" => !args.iter().any(|arg| arg.starts_with("--pre")),
        "find" => !args.iter().any(|arg| FIND_ACTIONS.contains(&arg.as_str())),
        "sed" => sed_prints_only(args),
        _ => false,
    }
}

/// Whether a `sed` call only prints lines by number: `-n` with a script such as `1,20p` or
/// `10p;30,$p`. Any other script could write a file (`w`) or run a command (`e`), and `-i`
/// edits the files in place.
fn sed_prints_only(args: &[String]) -> bool {
    let mut quiet = false;
    let mut scripts: Vec<Option<&String>> = Vec::new();
    let mut operands = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-n" | "--quiet" | "--silent" => quiet = true,
            "-e" | "--expression" => scripts.push(args.next()),
            "-E" | "-r" | "--regexp-extended" => {}
            option if option.starts_with('-') => return false,
            _ => operands.push(arg),
        }
    }
    // Without `-e`, the first operand is the script and the rest are files.
    if scripts.is_empty() {
        scripts.push(operands.first().copied());
    }
    quiet
        && scripts
            .iter()
            .all(|script| script.is_some_and(|s| prints_lines(s)))
}

/// Whether a `sed` script only prints lines by number.
fn prints_lines(script: &str) -> bool {
    !script.trim().is_empty()
        && script
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ',' | ';' | '$' | 'p' | ' ' | '\t'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(command: &str) -> Option<Vec<&str>> {
        // Leak the words so the cases read as string slices.
        words(command).map(|w| w.into_iter().map(|s| &*s.leak()).collect())
    }

    #[test]
    fn quotes_keep_their_symbols_inside_one_word() {
        assert_eq!(
            split(r#"rg -n "a|b;c&d" src/ tests/"#),
            Some(vec!["rg", "-n", "a|b;c&d", "src/", "tests/"])
        );
        assert_eq!(split("grep 'x > y' a"), Some(vec!["grep", "x > y", "a"]));
        assert_eq!(
            split(r#"cat "a \"b\"" c\ d"#),
            Some(vec!["cat", "a \"b\"", "c d"])
        );
        assert_eq!(split("  ls  "), Some(vec!["ls"]));
        assert_eq!(split("echo ''"), Some(vec!["echo", ""]));
        // Inside single quotes a `$(` is only text.
        assert_eq!(split("rg '$(x)'"), Some(vec!["rg", "$(x)"]));
    }

    #[test]
    fn symbols_outside_quotes_end_the_one_command() {
        for command in [
            "a | b",
            "a;b",
            "a && b",
            "a > f",
            "a < f",
            "a $(b)",
            "a `b`",
            "a \"$(b)\"",
            "a\nb",
            "a 'open",
            "a \"open",
            "a \\",
        ] {
            assert_eq!(words(command), None, "{command}");
        }
    }
}
