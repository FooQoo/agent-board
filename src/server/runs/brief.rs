//! The first message of a session the board starts with "Run now": the task, the notes the
//! person already sent to the card, and the few working rules the agent needs from the first
//! turn. The progress table of the card is not repeated here: the session-start hook of the
//! plugin already adds it to this session.

use super::publish::Publish;

/// The brief for `task_id`: its title and description, `handoff` (what the card's earlier
/// runs did, when a new session cannot resume theirs), every note waiting in the card's inbox
/// (oldest first), then the short rules. `project` is named in the first command so that the
/// session finds the project even when its folder is reached through another path.
pub(super) fn run_brief(
    task_id: i64,
    title: &str,
    description: &str,
    notes: &[String],
    handoff: Option<&str>,
    project: &str,
    finish: Finish,
) -> String {
    let mut brief = format!("# {title}\n\n{description}\n\n");
    if let Some(handoff) = handoff {
        brief.push_str(handoff.trim_end());
        brief.push_str("\n\n");
    }
    if !notes.is_empty() {
        brief.push_str("## Notes from the user\n\n");
        brief.push_str("The user sent these to this card before you started. Follow them.\n\n");
        for (index, note) in notes.iter().enumerate() {
            brief.push_str(&format!("### Note {}\n\n{}\n\n", index + 1, note.trim()));
        }
    }
    brief.push_str(&rules(task_id, project, finish));
    brief
}

/// How far a pull request can go when a planned result of the card is a merged pull request.
/// The card's own plan decides whether a pull request is part of its work; this is only what the
/// board allows the session to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Finish {
    /// The session may push, open a pull request, wait for CI, and merge.
    Merge,
    /// The session may push and open a pull request, and never merges it (a Codex session).
    PullRequest,
    /// The board does not publish: no rule about pushing is added.
    Local,
}

impl Finish {
    /// The most the board lets a session publish.
    pub(crate) fn for_publish(publish: Publish) -> Self {
        match publish {
            Publish::Merge => Finish::Merge,
            Publish::PullRequest => Finish::PullRequest,
            Publish::Off => Finish::Local,
        }
    }
}

/// The short working rules that end every first message of a card's session, with the block
/// that says how the card ends and, when the board allows it, the block for a pull request.
fn rules(task_id: i64, project: &str, finish: Finish) -> String {
    let mut rules = format!(
        "---\n\n\
         You are working on board task #{task_id}. The progress table of this card is added to this \
         session by the Agent Board hook; read it before you start.\n\n\
         - The board moved this card to Doing and set it running on this session's connection \
         when it launched you, so do not run `mv {task_id} doing` or `state {task_id} running` to \
         start it. While it waits for an answer it is Paused, and taking in the answer resumes \
         it.\n\
         - Work on this card only. Do not pick up another card.\n\
         - {}\n",
        crate::system::runs::turn_context::EXECUTION_COMMANDS
    );
    rules.push_str(&crate::system::runs::turn_context::working_rules(
        task_id, project,
    ));
    rules.push_str(&finish_rules(task_id, project));
    match finish {
        Finish::Merge => {
            rules.push_str(&pull_request_intro());
            rules.push_str(&super::publish::publish_rules(task_id, project));
        }
        Finish::PullRequest => {
            rules.push_str(&pull_request_intro());
            rules.push_str(&super::publish::pull_request_rules(task_id, project));
        }
        Finish::Local => {}
    }
    rules
}

/// How every card ends, whether or not it belongs to an epic: by its planned results. The card
/// lists them in `resultPlans`; the board does not look for a pull request, the session reads
/// the plans.
fn finish_rules(task_id: i64, project: &str) -> String {
    format!(
        "\n## Finish by the planned results\n\n\
         The card lists the results it plans to deliver (`resultPlans`) and its acceptance \
         conditions. Your work ends when you have delivered them, not at a commit.\n\n\
         1. Deliver each planned result when its condition is reached, with \
         `agboard --project \"{project}\" result add {task_id} --plan RP-<n> --summary \"<what was \
         made, in the user's words>\"`.\n\
         2. Check each acceptance condition you have met and verified with \
         `agboard --project \"{project}\" acceptance check {task_id} <AC-n>`.\n\
         3. Register the final result with `agboard --project \"{project}\" result add {task_id} \
         --final --summary \"<1 to 3 lines: what was made, in the user's words>\"`. If an \
         acceptance condition is still unmet, the board holds the final result and asks the \
         person; do not work around it.\n\
         4. The card completes by itself once the final result is recorded and every planned \
         result is delivered. Do not move the card to Done yourself, and stop after the final \
         result.\n"
    )
}

/// Where a pull request belongs to the card's work: only when a planned result says so.
fn pull_request_intro() -> String {
    "\n## If a planned result is a pull request\n\n\
     Read the card's planned results (`resultPlans`). Only when one of them says a pull request \
     is opened or merged, follow the publish rules below and register that result after you \
     have confirmed it (for a merge, confirm with `gh pr view <number> --json state` that it is \
     MERGED). When no planned result mentions a pull request, do not push, open a pull request, \
     or merge: end the card as described above.\n"
        .to_owned()
}

/// The first message of a run that resumes the card's saved session: continue from where the
/// session left off toward the acceptance conditions. The card is given as it is now, since a
/// person may have edited it since, with every note the session has not read, oldest first.
pub(super) fn continue_brief(
    task_id: i64,
    title: &str,
    description: &str,
    notes: &[String],
    project: &str,
    finish: Finish,
) -> String {
    let mut brief = format!(
        "Continue the work of board task #{task_id} from where you left off, toward its \
         acceptance conditions. The card as it is now follows; where it differs from what you \
         remember, it wins. Check what is already done before you repeat any of it.\n\n\
         ## The card now\n\n# {title}\n\n{description}\n\n"
    );
    if !notes.is_empty() {
        brief.push_str("## Notes from the user\n\n");
        brief.push_str("The user sent these to this card since your last run. Follow them.\n\n");
        for (index, note) in notes.iter().enumerate() {
            brief.push_str(&format!("### Note {}\n\n{}\n\n", index + 1, note.trim()));
        }
    }
    brief.push_str(&rules(task_id, project, finish));
    brief
}

/// The message typed into a running session: the notes the user sent to its card, oldest first.
pub(crate) fn live_brief(task_id: i64, notes: &[String]) -> String {
    let mut message = format!(
        "The user just sent {} for board task #{task_id}. Follow {} as you continue. {} listed \
         under `requests` in your progress table; acknowledge each with \
         `agboard message ack <id> --actor ai` once you have read it.\n\n",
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

/// The first message of the planning session a request without a target card starts: the
/// request, and the exact commands that register the plan in the Backlog. The session
/// plans; it never implements, so it must not change any file of the repository.
///
/// With `implement`, a request that needs only one small card is registered as that one card
/// in Todo, which the board starts itself; a larger plan still stops at the Backlog and the
/// session says why in its last message.
pub(crate) fn plan_brief(project: &str, request_id: &str, text: &str, implement: bool) -> String {
    let brief = plan_brief_backlog(project, request_id, text);
    if !implement {
        return brief;
    }
    let (head, _) = brief
        .split_once("2. When the questions are settled")
        .unwrap_or((&brief, ""));
    format!(
        "{head}\
         2. When the questions are settled, decide the size of the work. If one small card does \
         it all (a change one session can finish and check), create only that card, directly in \
         Todo, with everything the implementing session needs in its description, its acceptance \
         conditions (finished behavior only) and its planned results (`agboard skills task-template`): \
         `agboard --project \"{project}\" add \"<title>\" --assignee ai --actor ai --desc-file <file>`. \
         Do not pass `--backlog` and do not create an epic. The board starts that card by itself \
         when you finish; do not start it, and do not move it.\n\
         3. If the work needs more than one card, do not create the single Todo card. Register \
         the plan in the Backlog instead: create the epic with `agboard --project \"{project}\" epic \
         add <EPIC-ID> --name \"<name>\" --actor ai` and its document with `epic edit <EPIC-ID> \
         --document-file <file>`, create each task with `agboard --project \"{project}\" add \
         \"<title>\" --assignee ai --actor ai --backlog --epic <EPIC-ID> --desc-file <file>`, and \
         set the order with `epic edit <EPIC-ID> --waves <task ids>`. Never send a task to Todo \
         in this case. A person decides that on the board. Your last message must say that the \
         plan has several cards and why; the person reads it in the request.\n\
         4. This session plans only. Do not create, edit, or delete any file of the repository \
         (write the files named above outside it, for example under a temporary directory). The \
         card you create does the implementation.\n\
         5. This session runs in plan mode, and plan mode does not stop the `agboard` commands \
         above: they write only to the board's data area, outside the repository, and they are \
         exactly what this request expects, so run them. Do not write a plan file, and do not \
         wait for plan mode to end.\n\
         6. Finish by stating which card, or which epic and cards, you created, then stop.\n"
    )
}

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

fn plan_brief_backlog(project: &str, request_id: &str, text: &str) -> String {
    format!(
        "# Plan the request {request_id}\n\n\
         A person sent this request to the Agent Board project `{project}`. It names no card, \
         so you plan it here and you do not carry it out.\n\n\
         ## The request\n\n{text}\n\n---\n\n\
         ## What to do\n\n\
         The first message of this session ends with the project's progress table as it was \
         when the session started; read it first, then the epics and tasks the request touches, so the plan \
         reuses what exists. The Agent Board hooks do not run in this session, so the table is \
         not shown again: when you need the board as it is now, for example after answers \
         resume the session, run `agboard --project \"{project}\" progress --json`.\n\n\
         1. If anything is unclear, ask the person with `agboard --project \"{project}\" message ask \
         --actor ai --no-wait --kind decision --questions-json '<JSON>'` (choices and a \
         recommendation where you can; ask everything you need at once). Do not guess, and do \
         not wait for the answer: do not run `message wait`, and register no epic or card while a \
         question is open. End the session at once with a last message saying that the plan is \
         awaiting answers to the questions you asked (name their IDs). The board shows the request \
         as awaiting an answer, and when the person answers, it resumes this session with the \
         answers as its first message. Ask again the same way if the answers leave something \
         open.\n\
         2. When the questions are settled, register the plan. Create the epic: \
         `agboard --project \"{project}\" epic add <EPIC-ID> --name \"<name>\" --actor ai`, then write \
         its goal, scope, and completion conditions with `agboard --project \"{project}\" epic edit \
         <EPIC-ID> --document-file <file>`. Create each task in the Backlog, in work order: \
         `agboard --project \"{project}\" add \"<title>\" --assignee ai --actor ai --backlog \
         --epic <EPIC-ID> --desc-file <file>` (a human task uses `--assignee human`). Size each card to one pull request. Give every AI \
         card acceptance conditions that state the finished behavior only (never tests or CI \
         results) and `resultPlans` that reserve what it delivers; reserve a pull request merge \
         in the plan of the card that needs it, and when unsure put one pull request for the epic \
         in its last card's plan (`agboard skills task-template`). Finally set \
         the order as waves with `agboard --project \"{project}\" epic edit <EPIC-ID> --waves <task ids>`.\n\
         3. Register only in the Backlog. Never send a task to Todo, never start one, and never \
         move one to Doing; a person decides that on the board.\n\
         4. This session plans only. Do not create, edit, or delete any file of the repository \
         (write the files named above outside it, for example under a temporary directory).\n\
         5. This session runs in plan mode, and plan mode does not stop the `agboard` commands above: \
         they write only to the board's data area, outside the repository, and they are exactly \
         what this request expects, so run them. The epic and tasks you register are the plan; do \
         not write a plan file, and do not wait for plan mode to end.\n\
         6. Finish by stating which epic and which tasks you created, then stop.\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brief_keeps_the_task_and_adds_the_short_rules_without_the_table() {
        let brief = run_brief(
            7,
            "Fix it",
            "Details here.",
            &[],
            None,
            "Demo",
            Finish::Local,
        );
        assert!(brief.starts_with("# Fix it\n\nDetails here.\n"));
        assert!(brief.contains("board task #7"));
        assert!(brief.contains("`agboard --project \"Demo\" history add 7 --reason"));
        assert!(brief.contains("about every 30 minutes"));
        assert!(brief.contains("`agboard --project \"Demo\" message ask`"));
        assert!(brief.contains("only to your own cards"));
        assert!(brief.contains("The board moved this card to Doing and set it running"));
        assert!(brief.contains("do not run `mv 7 doing` or `state 7 running`"));
        assert!(brief.contains("Work on this card only"));
        assert!(!brief.contains(crate::env_name!("PROGRESS")));
        assert!(!brief.contains("Notes from the user"));
    }

    #[test]
    fn every_note_is_added_before_the_rules_in_order() {
        let notes = vec![
            "Use the new API.".to_owned(),
            "  Keep it small.\n".to_owned(),
        ];
        let brief = run_brief(7, "Fix it", "Details.", &notes, None, "Demo", Finish::Local);
        let first = brief.find("### Note 1\n\nUse the new API.").unwrap();
        let second = brief.find("### Note 2\n\nKeep it small.").unwrap();
        let rules = brief.find("---").unwrap();
        assert!(first < second && second < rules);
    }

    #[test]
    fn the_handoff_follows_the_card_and_comes_before_the_notes_and_rules() {
        let notes = vec!["Use the new API.".to_owned()];
        let handoff = "## What the earlier runs did\n\nThey added a file.\n";
        let brief = run_brief(
            7,
            "Fix it",
            "Details.",
            &notes,
            Some(handoff),
            "Demo",
            Finish::Local,
        );
        let card = brief.find("Details.").unwrap();
        let earlier = brief.find("## What the earlier runs did").unwrap();
        let note = brief.find("### Note 1").unwrap();
        let rules = brief.find("---").unwrap();
        assert!(card < earlier && earlier < note && note < rules);
    }

    #[test]
    fn the_continue_brief_asks_to_continue_with_the_card_now_and_its_notes() {
        let notes = vec!["Use the new API.".to_owned()];
        let brief = continue_brief(7, "Fix it", "Details now.", &notes, "Demo", Finish::Local);
        assert!(brief.starts_with("Continue the work of board task #7 from where you left off"));
        assert!(brief.contains("acceptance conditions"));
        let card = brief.find("# Fix it\n\nDetails now.").unwrap();
        let note = brief.find("### Note 1\n\nUse the new API.").unwrap();
        let rules = brief.find("---").unwrap();
        assert!(card < note && note < rules);
        assert!(brief.contains("`agboard --project \"Demo\" history add 7 --reason"));

        let without = continue_brief(7, "Fix it", "Details now.", &[], "Demo", Finish::Local);
        assert!(!without.contains("Notes from the user"));
    }

    #[test]
    fn the_publish_block_is_in_both_briefs_only_when_enabled() {
        for on in [true, false] {
            let finish = Finish::for_publish(if on { Publish::Merge } else { Publish::Off });
            let fresh = run_brief(7, "Fix it", "Details.", &[], None, "Demo", finish);
            let resumed = continue_brief(7, "Fix it", "Details.", &[], "Demo", finish);
            for brief in [fresh, resumed] {
                assert!(!brief.contains("## Finish at the commit"));
                assert_eq!(brief.contains("## Publish your work"), on);
                assert_eq!(brief.contains("gh pr create"), on);
                assert_eq!(
                    brief.contains("gh pr checks <number> --watch")
                        && brief.contains("never end your turn while you are waiting")
                        && brief.contains("If the command times out, run the same command again"),
                    on
                );
                assert!(!brief.contains("sleep"));
                assert!(!brief.contains("`gh pr checks <number>`"));
                assert_eq!(brief.contains("gh pr merge <number> --merge"), on);
                assert!(brief.contains("only to your own cards"));
                for instruction in [
                    "use the Write tool",
                    "`.agboard-scratch/`",
                    "Do not write them to `/tmp`",
                    "one operation per shell command",
                    "shell variables, and heredocs",
                ] {
                    assert!(brief.contains(instruction), "{instruction}");
                }
            }
        }
    }

    #[test]
    fn a_codex_brief_pushes_and_opens_the_pull_request_but_never_merges() {
        let finish = Finish::for_publish(Publish::PullRequest);
        assert_eq!(finish, Finish::PullRequest);
        let fresh = run_brief(7, "Fix it", "Details.", &[], None, "Demo", finish);
        let resumed = continue_brief(7, "Fix it", "Details.", &[], "Demo", finish);
        for brief in [fresh, resumed] {
            assert!(brief.contains("## Publish your work"));
            assert!(brief.contains("git push origin HEAD:<branch>"));
            assert!(brief.contains("gh pr create --head <branch>"));
            assert!(brief.contains("gh pr checks <number> --watch"));
            assert!(brief.contains("Never merge the pull request"));
            assert!(brief.contains("Do not use `-u` or `--set-upstream`"));
            assert!(!brief.contains("gh pr merge"));
            assert!(!brief.contains("--merge"));
        }
    }

    #[test]
    fn every_card_ends_by_its_planned_results_with_or_without_an_epic() {
        for publish in [Publish::Merge, Publish::PullRequest, Publish::Off] {
            let finish = Finish::for_publish(publish);
            let fresh = run_brief(7, "Fix it", "Details.", &[], None, "Demo", finish);
            let resumed = continue_brief(7, "Fix it", "Details.", &[], "Demo", finish);
            for brief in [fresh, resumed] {
                assert!(brief.contains("## Finish by the planned results"));
                assert!(brief.contains("result add 7 --plan RP-<n>"));
                assert!(brief.contains("acceptance check 7 <AC-n>"));
                assert!(brief.contains("result add 7 --final"));
                assert!(brief.contains("the board holds the final result and asks the person"));
                assert!(brief.contains("Do not move the card to Done yourself"));
                assert!(!brief.contains("## Finish at the commit"));
                assert!(!brief.contains("opened by the epic's run"));
                assert!(!brief.contains("mv 7 done"));
            }
        }
    }

    #[test]
    fn a_pull_request_is_part_of_the_work_only_when_a_planned_result_says_so() {
        for (publish, merges) in [(Publish::Merge, true), (Publish::PullRequest, false)] {
            let brief = run_brief(
                7,
                "Fix it",
                "Details.",
                &[],
                None,
                "Demo",
                Finish::for_publish(publish),
            );
            assert!(brief.contains("## If a planned result is a pull request"));
            assert!(brief.contains("Only when one of them says a pull request"));
            assert!(brief.contains("do not push, open a pull request, or merge"));
            assert!(brief.contains("`gh pr view <number> --json state`"));
            assert_eq!(brief.contains("gh pr merge <number> --merge"), merges);
        }
        let local = run_brief(7, "Fix it", "Details.", &[], None, "Demo", Finish::Local);
        assert!(!local.contains("If a planned result is a pull request"));
        assert!(!local.contains("gh pr"));
    }

    #[test]
    fn the_plan_brief_names_the_project_the_commands_and_the_backlog_rule() {
        let brief = plan_brief("demo", "Q-9", "Build the export.", false);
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
        assert!(brief.contains("plan mode does not stop the `agboard` commands"));
        assert!(brief.contains("which epic and which tasks you created"));
    }

    #[test]
    fn a_planning_session_asks_without_waiting_and_ends_awaiting_the_answer() {
        for implement in [false, true] {
            let brief = plan_brief("demo", "Q-9", "Build the export.", implement);
            assert!(
                brief.contains("message ask --actor ai --no-wait --kind decision"),
                "{brief}"
            );
            assert!(brief.contains("do not run `message wait`"), "{brief}");
            assert!(brief.contains("awaiting answers"), "{brief}");
            assert!(
                brief.contains("resumes this session with the answers as its first message"),
                "{brief}"
            );
            assert!(!brief.contains("and wait for the answer"), "{brief}");
        }
    }

    #[test]
    fn a_planning_session_reads_the_table_of_its_first_message_and_runs_without_hooks() {
        for implement in [false, true] {
            let brief = plan_brief("demo", "Q-9", "Build the export.", implement);
            assert!(
                brief.contains(
                    "The first message of this session ends with the project's progress table"
                ),
                "{brief}"
            );
            assert!(
                brief.contains("hooks do not run in this session"),
                "{brief}"
            );
            assert!(
                brief.contains("agboard --project \"demo\" progress --json"),
                "{brief}"
            );
            assert!(!brief.contains("progress hook"), "{brief}");
            assert!(!brief.contains("added to this session by"), "{brief}");
        }
    }

    #[test]
    fn the_implement_brief_makes_one_todo_card_or_stops_at_the_backlog() {
        let brief = plan_brief("demo", "Q-9", "Add hello.txt.", true);
        assert!(brief.contains("Add hello.txt."));
        assert!(brief.contains("add \"<title>\" --assignee ai --actor ai --desc-file <file>"));
        assert!(brief.contains("Do not pass `--backlog`"));
        assert!(brief.contains("needs more than one card"));
        assert!(brief.contains("the plan has several cards and why"));
        assert!(brief.contains("Do not create, edit, or delete any file of the repository"));
        let plain = plan_brief("demo", "Q-9", "Add hello.txt.", false);
        assert!(!plain.contains("Do not pass `--backlog`"));
    }
}
