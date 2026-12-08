//! The first message of the planning session that a note to a card that has not run yet starts.

/// The first message of the planning session a note to a card that has not run yet starts: the
/// card as it is now and the notes, oldest first. The session revises the card to follow the
/// notes; it never implements, never moves the card, and never starts it.
pub(crate) fn note_plan_brief(
    project: &str,
    task_id: i64,
    title: &str,
    description: &str,
    notes: &[String],
) -> String {
    let mut brief = format!(
        "# Revise board task #{task_id} to follow the user's notes\n\n\
         A person sent the notes below to task #{task_id} of the Agent Board project \
         `{project}`. The task has not run yet, so no agent works on it: you are its planning \
         agent. Revise the task so that it says what the notes ask for. You do not carry the \
         work out.\n\n\
         ## The task now\n\n# {title}\n\n{description}\n\n"
    );
    brief.push_str("## Notes from the user\n\n");
    for (index, note) in notes.iter().enumerate() {
        brief.push_str(&format!("### Note {}\n\n{}\n\n", index + 1, note.trim()));
    }
    brief.push_str(&format!(
        "---\n\n## What to do\n\n\
         The Agent Board hooks do not run in this session. When you need the board as it is \
         now, run `agboard --project \"{project}\" show {task_id} --json`.\n\n\
         1. Change what the notes ask for in the task: its title with `agboard --project \
         \"{project}\" edit {task_id} --title \"<title>\"`, and its body, acceptance conditions \
         and planned results by writing the whole TASK.md text (frontmatter included) to a file \
         outside the repository and running `agboard --project \"{project}\" edit {task_id} \
         --desc-file <file>`. Keep what the notes do not touch. Acceptance conditions state the \
         finished behavior only (`agboard skills task-template`).\n\
         2. If a note is unclear, ask the person with `agboard --project \"{project}\" message \
         ask --actor ai --task {task_id} --no-wait --kind decision --questions-json '<JSON>'` \
         (choices and a recommendation where you can), change nothing it depends on, and end \
         the session saying which question waits. Do not run `message wait`.\n\
         3. Do not move the task to another lane, do not start it, and do not create other \
         tasks. A person decides when it runs.\n\
         4. This session plans only. Do not create, edit, or delete any file of the repository. \
         It runs in plan mode, and plan mode does not stop the `agboard` commands above: they \
         write only to the board's data area, so run them.\n\
         5. Finish by stating in one to three lines what you changed in the task, then stop.\n"
    ));
    brief
}
