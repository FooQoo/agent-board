//! `agboard skills`: the text of the Agent Board Skill, served by the binary.
//!
//! The authoritative text is embedded at build time: `main.md` is the
//! Skill body, and `topics/` holds the references and templates it points to
//! with `agboard skills <topic>`. The plugin's `SKILL.md` is only a thin entry
//! that runs `agboard skills`, so the instructions always match the binary
//! that runs them.
//!
//! Printing reads nothing and writes nothing, and every answer, an unknown
//! topic included, is Markdown printed with exit code 0.
//!
//! The plugin runs the binary through its launcher script, which is not on
//! `PATH`. The launcher names itself in `AGBOARD_LAUNCHER`, and every text then
//! starts with a note that tells the agent how to run the commands it names.

/// The Skill body, as Markdown without frontmatter.
pub const MAIN_SKILL: &str = include_str!("main.md");

/// The topics: name and text.
pub const TOPICS: &[(&str, &str)] = &[
    ("project", include_str!("topics/project.md")),
    ("language", include_str!("topics/language.md")),
    ("files", include_str!("topics/files.md")),
    ("work-loop", include_str!("topics/work-loop.md")),
    ("file-format", include_str!("topics/file-format.md")),
    ("planning", include_str!("topics/planning.md")),
    (
        "fixed-epic-bodies",
        include_str!("topics/fixed-epic-bodies.md"),
    ),
    ("drafts", include_str!("topics/drafts.md")),
    ("phone", include_str!("topics/phone.md")),
    ("results", include_str!("topics/results.md")),
    ("return", include_str!("topics/return.md")),
    ("reverse-spec", include_str!("topics/reverse-spec.md")),
    ("release-report", include_str!("topics/release-report.md")),
    ("task-template", include_str!("topics/task-template.md")),
    ("epic-template", include_str!("topics/epic-template.md")),
    (
        "bug-epic-template",
        include_str!("topics/bug-epic-template.md"),
    ),
    (
        "enhancement-epic-template",
        include_str!("topics/enhancement-epic-template.md"),
    ),
];

/// The variable in which the plugin's launcher names itself.
pub const LAUNCHER: &str = crate::env_name!("LAUNCHER");

/// What `agboard skills [TOPIC]` prints: the main text, a topic, or, for a
/// name that is no topic, the list of topics. `launcher` is the plugin's
/// script that ran this binary, if one did.
pub fn render(topic: Option<&str>, launcher: Option<&str>) -> String {
    let text = match topic {
        None => MAIN_SKILL.to_string(),
        Some(topic) => match TOPICS.iter().find(|(name, _)| *name == topic) {
            Some((_, text)) => (*text).to_string(),
            None => unknown(topic),
        },
    };
    match launcher.filter(|path| !path.is_empty()) {
        Some(path) => format!("{}{text}", launcher_note(path)),
        None => text,
    }
}

/// How to run `agboard` through the launcher, as the first lines of a text.
fn launcher_note(path: &str) -> String {
    let program = env!("BRAND_COMMAND");
    let command = if path.ends_with(".ps1") {
        format!("powershell -NoProfile -ExecutionPolicy Bypass -File \"{path}\"")
    } else {
        format!("sh \"{path}\"")
    };
    format!(
        "> `{program}` is not on `PATH` here: the plugin runs it. Wherever these instructions name a `{program}` command, run `{command}` with the same arguments instead, for example `{command} progress --json`. Write it the same way when you show the user a command to run in their own terminal.\n\n"
    )
}

fn unknown(topic: &str) -> String {
    let list: Vec<String> = TOPICS
        .iter()
        .map(|(name, _)| format!("- `agboard skills {name}`"))
        .collect();
    format!(
        "# No topic named `{topic}`\n\nThe topics of this agboard (version {}) are:\n\n{}\n\n`agboard skills` without a topic prints the main instructions. If a topic you were told to read is missing, this agboard may be older than the text that named it: ask the user to update the Agent Board plugin.\n",
        env!("CARGO_PKG_VERSION"),
        list.join("\n"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_main_text_has_no_frontmatter_and_names_no_file_the_plugin_lacks() {
        assert!(MAIN_SKILL.starts_with("# Agent Board\n"));
        for stale in ["references/", "SKILL.md"] {
            assert!(!MAIN_SKILL.contains(stale), "the text mentions {stale}");
        }
        // `assets/<attachment-id>` is the image path of a task body.
        assert!(
            !MAIN_SKILL
                .replace("assets/<attachment-id>", "")
                .contains("assets/")
        );
    }

    #[test]
    fn with_a_launcher_every_text_says_how_to_run_the_commands() {
        let text = render(None, Some("/a b/scripts/agboard"));
        assert!(
            text.contains("`sh \"/a b/scripts/agboard\" progress --json`"),
            "{text}"
        );
        assert!(text.ends_with(MAIN_SKILL));
        let topic = render(Some("project"), Some(r"C:\a b\agboard.ps1"));
        assert!(
            topic.contains(r#"-File "C:\a b\agboard.ps1" progress --json`"#),
            "{topic}"
        );
    }

    #[test]
    fn without_a_launcher_the_text_is_as_written() {
        assert_eq!(render(None, None), MAIN_SKILL);
        assert_eq!(render(None, Some("")), MAIN_SKILL);
    }

    #[test]
    fn every_topic_the_text_names_exists() {
        let all = std::iter::once(MAIN_SKILL).chain(TOPICS.iter().map(|(_, text)| *text));
        for text in all {
            for (at, _) in text.match_indices("agboard skills ") {
                let name: String = text[at + "agboard skills ".len()..]
                    .chars()
                    .take_while(|c| c.is_ascii_lowercase() || *c == '-')
                    .collect();
                if name.is_empty() {
                    continue;
                }
                assert!(
                    TOPICS.iter().any(|(topic, _)| *topic == name),
                    "the text names the topic {name}, which does not exist"
                );
            }
        }
    }

    /// Claude Code inlines the output of a `!` command only up to about
    /// 30,000 characters; a longer output is cut to a short preview and the
    /// rest goes to a file the model may never read. Keep a margin.
    const INLINE_LIMIT: usize = 28_000;

    #[test]
    fn every_text_stays_under_the_claude_code_injection_limit() {
        let all = std::iter::once(("the main text", MAIN_SKILL))
            .chain(TOPICS.iter().map(|(name, text)| (*name, *text)));
        for (name, text) in all {
            let chars = text.chars().count();
            assert!(
                chars <= INLINE_LIMIT,
                "{name} has {chars} characters. Claude Code inlines a `!` command's output only up to about 30,000 characters, so keep each text at {INLINE_LIMIT} or fewer: move situational sections into a topic."
            );
        }
    }

    #[test]
    fn every_topic_is_named_by_the_main_text_or_another_topic() {
        for (name, _) in TOPICS {
            let command = format!("agboard skills {name}");
            assert!(
                MAIN_SKILL.contains(&command)
                    || TOPICS.iter().any(|(_, text)| text.contains(&command)),
                "nothing points at the topic {name}"
            );
        }
    }
}
