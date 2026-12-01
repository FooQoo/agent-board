//! The first message of a session the board starts with "Run now": the task, the notes the
//! person already sent to the card, and the few working rules the agent needs from the first
//! turn. The project's progress table is not repeated here: the session-start hook of the
//! plugin already adds it to this session.

use super::run_publish::Publish;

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
    finish: Finish<'_>,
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

/// Where a card's session stops when its work is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Finish<'a> {
    /// The session pushes, opens a pull request, waits for CI, and merges.
    Merge,
    /// The session pushes and opens a pull request, and never merges it (a Codex session).
    PullRequest,
    /// The card belongs to this epic: the session ends at its commit, and the epic's run opens
    /// the one pull request after every card is committed.
    Commit { epic: &'a str },
    /// The board does not publish: no rule about pushing is added.
    Local,
}

impl<'a> Finish<'a> {
    /// The finish of a card in `epic` (if any) when the board would publish its work this far.
    pub(crate) fn for_card(epic: Option<&'a str>, publish: Publish) -> Self {
        match (epic, publish) {
            (Some(epic), _) => Finish::Commit { epic },
            (None, Publish::Merge) => Finish::Merge,
            (None, Publish::PullRequest) => Finish::PullRequest,
            (None, Publish::Off) => Finish::Local,
        }
    }
}

/// The short working rules that end every first message of a card's session, with the block
/// that says where the session stops.
fn rules(task_id: i64, project: &str, finish: Finish<'_>) -> String {
    let mut rules = format!(
        "---\n\n\
         You are working on board task #{task_id}. The project's progress table is added to this \
         session by the Remote Agent Project hook; read it before you start.\n\n\
         - The board moved this card to Doing and set it running on this session's connection \
         when it launched you, so do not run `mv {task_id} doing` or `state {task_id} running` to \
         start it. While it waits for an answer it is Paused, and taking in the answer resumes \
         it.\n\
         - Work on this card only. Do not pick up another card, even when the progress table \
         lists one as next.\n\
         - {}\n",
        crate::agent::turn_context::EXECUTION_COMMANDS
    );
    rules.push_str(&crate::agent::turn_context::working_rules(task_id, project));
    match finish {
        Finish::Merge => rules.push_str(&super::run_publish::publish_rules(task_id, project)),
        Finish::PullRequest => {
            rules.push_str(&super::run_publish::pull_request_rules(task_id, project))
        }
        Finish::Commit { epic } => rules.push_str(&commit_rules(task_id, project, epic)),
        Finish::Local => {}
    }
    rules
}

/// The block for a card of an epic: the card ends at its commit. Only the epic's run pushes and
/// opens the pull request, once, after every card of the epic is committed.
fn commit_rules(task_id: i64, project: &str, epic: &str) -> String {
    format!(
        "\n## Finish at the commit\n\n\
         This card belongs to epic {epic}. Its pull request is opened by the epic's run, once, \
         after every card of the epic is committed, so this card is done at its commit.\n\n\
         1. Make one commit for the card on this branch, following the repository's AGENTS.md or \
         CONTRIBUTING, with a conventional commit message and without any `#<number>` \
         reference.\n\
         2. Do not push, open a pull request, wait for CI, or merge.\n\
         3. Check the acceptance conditions the work meets with `rap --project \"{project}\" \
         acceptance check {task_id} <AC-n>`, record the commit in the card's history with \
         `rap --project \"{project}\" history add {task_id} --reason \"<commit and one line>\"`, \
         and move the card to Done with `rap --project \"{project}\" mv {task_id} done`. Then \
         stop.\n"
    )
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
    finish: Finish<'_>,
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
pub(super) fn live_brief(task_id: i64, notes: &[String]) -> String {
    let mut message = format!(
        "The user just sent {} for board task #{task_id}. Follow {} as you continue. {} listed \
         under `requests` in your progress table; acknowledge each with \
         `rap message ack <id> --actor ai` once you have read it.\n\n",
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
pub(super) fn plan_brief(project: &str, request_id: &str, text: &str, implement: bool) -> String {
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
         Todo, with everything the implementing session needs in its description: \
         `rap --project \"{project}\" add \"<title>\" --assignee ai --actor ai --desc-file <file>`. \
         Do not pass `--backlog` and do not create an epic. The board starts that card by itself \
         when you finish; do not start it, and do not move it.\n\
         3. If the work needs more than one card, do not create the single Todo card. Register \
         the plan in the Backlog instead: create the epic with `rap --project \"{project}\" epic \
         add <EPIC-ID> --name \"<name>\" --actor ai` and its document with `epic edit <EPIC-ID> \
         --document-file <file>`, create each task with `rap --project \"{project}\" add \
         \"<title>\" --assignee ai --actor ai --backlog --epic <EPIC-ID> --desc-file <file>`, and \
         set the order with `epic edit <EPIC-ID> --waves <task ids>`. Never send a task to Todo \
         in this case. A person decides that on the board. Your last message must say that the \
         plan has several cards and why; the person reads it in the request.\n\
         4. This session plans only. Do not create, edit, or delete any file of the repository \
         (write the files named above outside it, for example under a temporary directory). The \
         card you create does the implementation.\n\
         5. This session runs in plan mode, and plan mode does not stop the `rap` commands \
         above: they write only to the board's data area, outside the repository, and they are \
         exactly what this request expects, so run them. Do not write a plan file, and do not \
         wait for plan mode to end.\n\
         6. The progress hook may say you edited files or suggest picking up a task. Ignore it: \
         this session is not a card.\n\
         7. Finish by stating which card, or which epic and cards, you created, then stop.\n"
    )
}

fn plan_brief_backlog(project: &str, request_id: &str, text: &str) -> String {
    format!(
        "# Plan the request {request_id}\n\n\
         A person sent this request to the Remote Agent Project project `{project}`. It names no card, \
         so you plan it here and you do not carry it out.\n\n\
         ## The request\n\n{text}\n\n---\n\n\
         ## What to do\n\n\
         The project's progress table is added to this session by the Remote Agent Project hook; read it \
         first, then the epics and tasks the request touches, so the plan reuses what exists.\n\n\
         1. If anything is unclear, ask the person with `rap --project \"{project}\" message ask \
         --actor ai --questions-json '<JSON>'` (choices and a recommendation where you can) and \
         wait for the answer. Do not guess. Ask again the same way if the answers leave something \
         open.\n\
         2. When the questions are settled, register the plan. Create the epic: \
         `rap --project \"{project}\" epic add <EPIC-ID> --name \"<name>\" --actor ai`, then write \
         its goal, scope, and completion conditions with `rap --project \"{project}\" epic edit \
         <EPIC-ID> --document-file <file>`. Create each task in the Backlog, in work order: \
         `rap --project \"{project}\" add \"<title>\" --assignee ai --actor ai --backlog \
         --epic <EPIC-ID> --desc-file <file>` (a human task uses `--assignee human`). Finally set \
         the order as waves with `rap --project \"{project}\" epic edit <EPIC-ID> --waves <task ids>`.\n\
         3. Register only in the Backlog. Never send a task to Todo, never start one, and never \
         move one to Doing; a person decides that on the board.\n\
         4. This session plans only. Do not create, edit, or delete any file of the repository \
         (write the files named above outside it, for example under a temporary directory).\n\
         5. This session runs in plan mode, and plan mode does not stop the `rap` commands above: \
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
        assert!(brief.contains("`rap --project \"Demo\" history add 7 --reason"));
        assert!(brief.contains("about every 30 minutes"));
        assert!(brief.contains("`rap --project \"Demo\" message ask`"));
        assert!(brief.contains("only to your own cards"));
        assert!(brief.contains("The board moved this card to Doing and set it running"));
        assert!(brief.contains("do not run `mv 7 doing` or `state 7 running`"));
        assert!(brief.contains("Work on this card only"));
        assert!(!brief.contains("RAP_PROGRESS"));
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
        assert!(brief.contains("`rap --project \"Demo\" history add 7 --reason"));

        let without = continue_brief(7, "Fix it", "Details now.", &[], "Demo", Finish::Local);
        assert!(!without.contains("Notes from the user"));
    }

    #[test]
    fn the_publish_block_is_in_both_briefs_only_when_enabled() {
        for on in [true, false] {
            let finish = Finish::for_card(None, if on { Publish::Merge } else { Publish::Off });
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
                    "`.rap-scratch/`",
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
        let finish = Finish::for_card(None, Publish::PullRequest);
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
    fn a_card_of_an_epic_ends_at_its_commit_and_never_publishes() {
        for publish in [Publish::Merge, Publish::PullRequest, Publish::Off] {
            let finish = Finish::for_card(Some("RUN"), publish);
            assert_eq!(finish, Finish::Commit { epic: "RUN" });
            let fresh = run_brief(7, "Fix it", "Details.", &[], None, "Demo", finish);
            let resumed = continue_brief(7, "Fix it", "Details.", &[], "Demo", finish);
            for brief in [fresh, resumed] {
                assert!(brief.contains("## Finish at the commit"));
                assert!(brief.contains("This card belongs to epic RUN."));
                assert!(brief.contains("Make one commit for the card"));
                assert!(brief.contains("Do not push, open a pull request, wait for CI, or merge."));
                assert!(brief.contains("`rap --project \"Demo\" mv 7 done`"));
                assert!(!brief.contains("## Publish your work"));
                assert!(!brief.contains("gh pr"));
                assert!(!brief.contains("Push the branch"));
            }
        }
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
        assert!(brief.contains("plan mode does not stop the `rap` commands"));
        assert!(brief.contains("which epic and which tasks you created"));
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
