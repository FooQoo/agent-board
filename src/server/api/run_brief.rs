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

/// The first message of the planning session a request without a target card starts: the
/// request, and the exact commands that register the plan in the Backlog. The session
/// plans; it never implements, so it must not change any file of the repository.
pub(super) fn plan_brief(project: &str, request_id: &str, text: &str) -> String {
    format!(
        "# Plan the request {request_id}\n\n\
         A person sent this request to the Agent Project project `{project}`. It names no card, \
         so you plan it here and you do not carry it out.\n\n\
         ## The request\n\n{text}\n\n---\n\n\
         ## What to do\n\n\
         The project's progress table is added to this session by the Agent Project hook; read it \
         first, then the epics and tasks the request touches, so the plan reuses what exists.\n\n\
         1. If anything is unclear, ask the person with `agpj --project \"{project}\" message ask \
         --actor ai --questions-json '<JSON>'` (choices and a recommendation where you can) and \
         wait for the answer. Do not guess. Ask again the same way if the answers leave something \
         open.\n\
         2. When the questions are settled, register the plan. Create the epic: \
         `agpj --project \"{project}\" epic add <EPIC-ID> --name \"<name>\" --actor ai`, then write \
         its goal, scope, and completion conditions with `agpj --project \"{project}\" epic edit \
         <EPIC-ID> --document-file <file>`. Create each task in the Backlog, in work order: \
         `agpj --project \"{project}\" add \"<title>\" --assignee ai --actor ai --backlog \
         --epic <EPIC-ID> --desc-file <file>` (a human task uses `--assignee human`). Finally set \
         the order as waves with `agpj --project \"{project}\" epic edit <EPIC-ID> --waves <task ids>`.\n\
         3. Register only in the Backlog. Never send a task to Todo, never start one, and never \
         move one to Doing; a person decides that on the board.\n\
         4. This session plans only. Do not create, edit, or delete any file of the repository \
         (write the files named above outside it, for example under a temporary directory).\n\
         5. This session runs in plan mode, and plan mode does not stop the `agpj` commands above: \
         they write only to the board's data area, outside the repository, and they are exactly \
         what this request expects, so run them. The epic and tasks you register are the plan; do \
         not write a plan file, and do not wait for plan mode to end.\n\
         6. The progress hook may say you edited files or suggest picking up a task. Ignore it: \
         this session is not a card.\n\
         7. Finish by stating which epic and which tasks you created, then stop.\n"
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

    #[test]
    fn the_plan_brief_names_the_project_the_commands_and_the_backlog_rule() {
        let brief = plan_brief("demo", "Q-9", "Build the export.");
        assert!(brief.starts_with("# Plan the request Q-9\n"));
        assert!(brief.contains("Build the export."));
        assert!(brief.contains("`demo`"));
        for command in [
            "message ask",
            "epic add <EPIC-ID>",
            "epic edit",
            "add \"<title>\"",
            "--backlog",
            "--waves",
        ] {
            assert!(brief.contains(command), "{command}");
        }
        assert!(brief.contains("--project \"demo\""));
        assert!(brief.contains("Never send a task to Todo"));
        assert!(brief.contains("Do not create, edit, or delete any file of the repository"));
        assert!(brief.contains("plan mode does not stop the `agpj` commands"));
        assert!(brief.contains("which epic and which tasks you created"));
    }
}
