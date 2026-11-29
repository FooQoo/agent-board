//! `agpj skills`: the text of the Agent Project Skill, served by the binary.
//!
//! The authoritative text is embedded at build time: `agent-project.md` is the
//! Skill body, and `topics/` holds the references and templates it points to
//! with `agpj skills <topic>`. The plugin's `SKILL.md` is only a thin entry
//! that runs `agpj skills`, so the instructions always match the binary
//! that runs them.
//!
//! Printing reads nothing and writes nothing, and every answer, an unknown
//! topic included, is Markdown printed with exit code 0.

/// The Skill body, as Markdown without frontmatter.
pub const AGENT_PROJECT: &str = include_str!("agent-project.md");

/// The topics: name and text.
pub const TOPICS: &[(&str, &str)] = &[
    ("project", include_str!("topics/project.md")),
    ("language", include_str!("topics/language.md")),
    ("files", include_str!("topics/files.md")),
    ("requests", include_str!("topics/requests.md")),
    ("work-loop", include_str!("topics/work-loop.md")),
    ("questions", include_str!("topics/questions.md")),
    ("sleep", include_str!("topics/sleep.md")),
    ("brainstorm", include_str!("topics/brainstorm.md")),
    ("waiting", include_str!("topics/waiting.md")),
    ("file-format", include_str!("topics/file-format.md")),
    ("listening", include_str!("topics/listening.md")),
    ("planning", include_str!("topics/planning.md")),
    (
        "fixed-epic-bodies",
        include_str!("topics/fixed-epic-bodies.md"),
    ),
    ("drafts", include_str!("topics/drafts.md")),
    ("phone", include_str!("topics/phone.md")),
    ("results", include_str!("topics/results.md")),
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

/// What `agpj skills [TOPIC]` prints: the main text, a topic, or, for a
/// name that is no topic, the list of topics.
pub fn render(topic: Option<&str>) -> String {
    let Some(topic) = topic else {
        return AGENT_PROJECT.to_string();
    };
    match TOPICS.iter().find(|(name, _)| *name == topic) {
        Some((_, text)) => (*text).to_string(),
        None => unknown(topic),
    }
}

fn unknown(topic: &str) -> String {
    let list: Vec<String> = TOPICS
        .iter()
        .map(|(name, _)| format!("- `agpj skills {name}`"))
        .collect();
    format!(
        "# No topic named `{topic}`\n\nThe topics of this agpj (version {}) are:\n\n{}\n\n`agpj skills` without a topic prints the main instructions. If a topic you were told to read is missing, this agpj may be older than the plugin that named it: ask the user to upgrade agpj.\n",
        env!("CARGO_PKG_VERSION"),
        list.join("\n"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_main_text_has_no_frontmatter_and_names_no_file_the_plugin_lacks() {
        assert!(AGENT_PROJECT.starts_with("# Agent Project\n"));
        for stale in ["references/", "SKILL.md"] {
            assert!(!AGENT_PROJECT.contains(stale), "the text mentions {stale}");
        }
        // `assets/<attachment-id>` is the image path of a task body.
        assert!(
            !AGENT_PROJECT
                .replace("assets/<attachment-id>", "")
                .contains("assets/")
        );
    }

    #[test]
    fn every_topic_the_text_names_exists() {
        let all = std::iter::once(AGENT_PROJECT).chain(TOPICS.iter().map(|(_, text)| *text));
        for text in all {
            for (at, _) in text.match_indices("agpj skills ") {
                let name: String = text[at + "agpj skills ".len()..]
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
        let all = std::iter::once(("the main text", AGENT_PROJECT))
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
            let command = format!("agpj skills {name}");
            assert!(
                AGENT_PROJECT.contains(&command)
                    || TOPICS.iter().any(|(_, text)| text.contains(&command)),
                "nothing points at the topic {name}"
            );
        }
    }
}
