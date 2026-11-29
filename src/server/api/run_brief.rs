//! The first message of a session the board starts with "Run now": the task, the notes the
//! person already sent to the card, and the few working rules the agent needs from the first
//! turn. The project's progress table is not repeated here: the session-start hook of the
//! plugin already adds it to this session.

/// The brief for `task_id`: its title and description, every note waiting in the card's inbox
/// (oldest first), then the short rules. `project` is named in the first command so that the
/// session finds the project even when its folder is reached through another path.
pub(super) fn run_brief(
    task_id: i64,
    title: &str,
    description: &str,
    notes: &[String],
    project: &str,
) -> String {
    let mut brief = format!("# {title}\n\n{description}\n\n");
    if !notes.is_empty() {
        brief.push_str("## Notes from the user\n\n");
        brief.push_str("The user sent these to this card before you started. Follow them.\n\n");
        for (index, note) in notes.iter().enumerate() {
            brief.push_str(&format!("### Note {}\n\n{}\n\n", index + 1, note.trim()));
        }
    }
    brief.push_str(&format!(
        "---\n\n\
         You are working on board task #{task_id}. The project's progress table is added to this \
         session by the Agent Project hook; read it before you start.\n\n\
         - Write only to your own cards.\n\
         - Record confirmed progress with `agpj --project \"{project}\" history add {task_id} --reason \"<what you confirmed>\"` \
         about every 30 minutes.\n\
         - Ask the user with `agpj --project \"{project}\" message ask` and wait for the answer; do not guess.\n"
    ));
    brief
}

/// The first message of a resumed session: the notes the user sent while the card was
/// stopped, oldest first. The session already knows the task, so nothing else is repeated.
pub(super) fn resume_brief(task_id: i64, notes: &[String]) -> String {
    let mut brief = format!(
        "The user sent {} while you were stopped. Follow {} and then continue the work of board \
         task #{task_id}.\n\n",
        if notes.len() == 1 { "a note" } else { "notes" },
        if notes.len() == 1 { "it" } else { "them" },
    );
    for (index, note) in notes.iter().enumerate() {
        brief.push_str(&format!("### Note {}\n\n{}\n\n", index + 1, note.trim()));
    }
    brief
}

/// The message typed into a running session: the notes the user sent to its card, oldest first.
pub(super) fn live_brief(task_id: i64, notes: &[String]) -> String {
    let mut message = format!(
        "The user just sent {} for board task #{task_id}. Follow {} as you continue. {} listed \
         under `requests` in your progress table; acknowledge each with \
         `agpj message ack <id> --actor ai` once you have read it.\n\n",
        if notes.len() == 1 { "a note" } else { "notes" },
        if notes.len() == 1 { "it" } else { "them" },
        if notes.len() == 1 {
            "It is"
        } else {
            "They are"
        },
    );
    for (index, note) in notes.iter().enumerate() {
        message.push_str(&format!("### Note {}\n\n{}\n\n", index + 1, note.trim()));
    }
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brief_keeps_the_task_and_adds_the_short_rules_without_the_table() {
        let brief = run_brief(7, "Fix it", "Details here.", &[], "Demo");
        assert!(brief.starts_with("# Fix it\n\nDetails here.\n"));
        assert!(brief.contains("board task #7"));
        assert!(brief.contains("`agpj --project \"Demo\" history add 7 --reason"));
        assert!(brief.contains("about every 30 minutes"));
        assert!(brief.contains("`agpj --project \"Demo\" message ask`"));
        assert!(brief.contains("only to your own cards"));
        assert!(!brief.contains("AGPJ_PROGRESS"));
        assert!(!brief.contains("Notes from the user"));
    }

    #[test]
    fn every_note_is_added_before_the_rules_in_order() {
        let notes = vec![
            "Use the new API.".to_owned(),
            "  Keep it small.\n".to_owned(),
        ];
        let brief = run_brief(7, "Fix it", "Details.", &notes, "Demo");
        let first = brief.find("### Note 1\n\nUse the new API.").unwrap();
        let second = brief.find("### Note 2\n\nKeep it small.").unwrap();
        let rules = brief.find("---").unwrap();
        assert!(first < second && second < rules);
    }
}
