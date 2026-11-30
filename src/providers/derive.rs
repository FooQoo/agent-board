//! Making an id and a label for a provider the user did not name: from what the provider said
//! about itself (`agentInfo`), or from the file name of its command.

use std::path::Path;

use super::RESERVED_IDS;
use super::initialize::Initialized;

/// The longest id.
const MAX_ID: usize = 32;

/// A slug of `text`: lowercase `a-z` and `0-9`, other runs replaced by one `-`, at most 32
/// characters, never empty.
pub fn slugify(text: &str) -> String {
    let mut slug = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug: String = slug.chars().take(MAX_ID).collect();
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "provider".to_owned()
    } else {
        slug.to_owned()
    }
}

/// The name of the executable in `command`, without its folder or extension.
fn basename(command: &str) -> String {
    let path = Path::new(command.trim());
    path.file_stem()
        .or_else(|| path.file_name())
        .map_or_else(|| command.to_owned(), |n| n.to_string_lossy().into_owned())
}

/// The id a command gets when nothing better is known.
pub fn slug_of_command(command: &str) -> String {
    slugify(&basename(command))
}

/// The id and label to register `command` under: from what it said about itself when it said
/// a name, else from the file name of the command. The id is not yet made unique.
pub fn identity(said: Option<&Initialized>, command: &str) -> (String, String) {
    match said.and_then(|s| Some((s.name.as_deref()?, s))) {
        Some((name, said)) => {
            let label = said.title.as_deref().unwrap_or(name);
            let label: String = label.chars().filter(|c| !c.is_control()).take(50).collect();
            (slugify(name), label.trim().to_owned())
        }
        None => (slug_of_command(command), title_of(command)),
    }
}

/// `my-agent` as `My Agent`.
pub fn title_case(text: &str) -> String {
    let words: Vec<String> = text
        .split(|c: char| c == '-' || c == '_' || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect::<String>()
            })
        })
        .collect();
    words.join(" ")
}

/// The label a command gets when nothing better is known.
pub fn title_of(command: &str) -> String {
    let title = title_case(&basename(command));
    if title.is_empty() {
        "Provider".to_owned()
    } else {
        title.chars().take(50).collect()
    }
}

/// `base`, or `base-2`, `base-3`, ... when `taken` says it is in use or it is reserved.
pub fn unique_id(base: &str, taken: impl Fn(&str) -> bool) -> String {
    let free = |id: &str| !RESERVED_IDS.contains(&id) && !taken(id);
    if free(base) {
        return base.to_owned();
    }
    (2..)
        .map(|n| {
            let suffix = format!("-{n}");
            let keep = MAX_ID - suffix.len();
            let head: String = base.chars().take(keep).collect();
            format!("{}{suffix}", head.trim_end_matches('-'))
        })
        .find(|id| free(id))
        .unwrap_or_else(|| base.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_slugs_and_labels() {
        assert_eq!(slugify("Example Agent!"), "example-agent");
        assert_eq!(slugify("  "), "provider");
        assert_eq!(slugify(&"a".repeat(40)).len(), 32);
        assert_eq!(
            slug_of_command("/usr/local/bin/example-agent.exe"),
            "example-agent"
        );
        assert_eq!(title_of("/bin/example-agent"), "Example Agent");
    }

    #[test]
    fn a_taken_or_reserved_id_gets_a_number() {
        let taken = |id: &str| id == "example" || id == "example-2";
        assert_eq!(unique_id("example", taken), "example-3");
        assert_eq!(unique_id("free", taken), "free");
        assert_eq!(unique_id("codex", |_| false), "codex-2");
        assert_eq!(unique_id("claude-code", |_| false), "claude-code-2");
    }
}
