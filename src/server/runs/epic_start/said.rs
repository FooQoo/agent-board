//! What a person says to an epic's run along with its start, and how the live session hears it.

/// The message typed into the live session of the epic's run: a note of the person, or the
/// answers (as `run_answers` writes them) to questions the run asked.
pub(super) fn live_message(epic: &str, text: &str, answers: bool) -> String {
    let text = text.trim();
    if answers {
        format!(
            "The person answered questions you asked in epic {epic}. Continue with these answers.\n\n{text}"
        )
    } else {
        format!("The user sent a note for epic {epic}. Follow it as you go on.\n\n{text}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_and_answers_are_told_apart() {
        assert!(live_message("E-1", " Go. ", false).starts_with("The user sent a note"));
        let answers = live_message("E-1", "### Q-1: Which?", true);
        assert!(answers.contains("answered questions you asked in epic E-1"));
        assert!(answers.ends_with("### Q-1: Which?"));
    }
}
