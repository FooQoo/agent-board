//! The first message of a session the board starts with "Run now": the task, and the few
//! working rules the agent needs from the first turn. The project's progress table is not
//! repeated here: the session-start hook of the plugin already adds it to this session.

/// The brief for `task_id`: its title and description, then the short rules.
pub(super) fn run_brief(task_id: i64, title: &str, description: &str) -> String {
    format!(
        "# {title}\n\n{description}\n\n---\n\n\
         You are working on board task #{task_id}. The project's progress table is added to this \
         session by the Agent Project hook; read it before you start.\n\n\
         - Write only to your own cards.\n\
         - Record confirmed progress with `agpj history add {task_id} --reason \"<what you confirmed>\"` \
         about every 30 minutes.\n\
         - Ask the user with `agpj message ask` and wait for the answer; do not guess.\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brief_keeps_the_task_and_adds_the_short_rules_without_the_table() {
        let brief = run_brief(7, "Fix it", "Details here.");
        assert!(brief.starts_with("# Fix it\n\nDetails here.\n"));
        assert!(brief.contains("board task #7"));
        assert!(brief.contains("`agpj history add 7 --reason"));
        assert!(brief.contains("about every 30 minutes"));
        assert!(brief.contains("`agpj message ask`"));
        assert!(brief.contains("only to your own cards"));
        assert!(!brief.contains("AGPJ_PROGRESS"));
    }
}
