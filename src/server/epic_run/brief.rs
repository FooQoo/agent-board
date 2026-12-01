//! The first message of an epic's parent session: the epic, its cards in order, and the rules of
//! the run. One agent, one worktree, one branch, and one pull request carry the whole epic; each
//! card ends with one commit, and the pull request comes after the last commit.

use crate::agent::turn_context::EXECUTION_COMMANDS;
use crate::rap::scheduler::SUBAGENTS_MARKER;
use crate::server::api::card_session::BriefInput;
use crate::server::api::run_publish::{CODEX_PUSH, Publish, READ_CI_LOG};

/// How the parent session gets the cards done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Mode {
    /// One subagent for each card; the parent keeps only each card's summary. `codex` marks a
    /// Codex session, which needs `multi_agent_v2` turned on when it starts.
    Subagents { codex: bool },
    /// The simple version: the session does the cards itself, one after another, because the
    /// agent's tool cannot start subagents (the reason is shown to the person).
    Sequential { reason: String },
}

/// One card of the run, as the brief lists it.
pub(crate) struct CardLine {
    pub id: i64,
    pub title: String,
}

/// What the brief is built from.
pub(crate) struct Plan<'a> {
    pub project: &'a str,
    pub epic_id: &'a str,
    pub epic_name: &'a str,
    pub epic_body: &'a str,
    /// The cards still to do, in order.
    pub cards: &'a [CardLine],
    /// Where the run stands, as `progress::render` wrote it from the recorded facts.
    pub progress: &'a str,
    pub mode: Mode,
}

pub(crate) fn brief(plan: &Plan<'_>, input: &BriefInput<'_>) -> String {
    let Plan {
        project,
        epic_id,
        epic_name,
        ..
    } = plan;
    let mut text = match plan.mode {
        Mode::Subagents { codex: true } => format!("{SUBAGENTS_MARKER}\n"),
        _ => String::new(),
    };
    text.push_str(&if input.resume {
        format!(
            "Continue the run of epic {epic_id} from where you left off. Check what is already \
             done before you repeat any of it: `git log` on this branch shows the commits, and the \
             cards below that are Done are finished. The epic and the cards as they are now \
             follow; where they differ from what you remember, they win.\n\n"
        )
    } else {
        String::new()
    });
    text.push_str(&format!(
        "# Epic {epic_id}: {epic_name}\n\n{}\n\n",
        plan.epic_body.trim()
    ));
    if !input.notes.is_empty() {
        text.push_str("## Notes from the user\n\nFollow them.\n\n");
        for (index, note) in input.notes.iter().enumerate() {
            text.push_str(&format!("### Note {}\n\n{}\n\n", index + 1, note.trim()));
        }
    }
    text.push_str(&format!(
        "---\n\n## The run\n\n\
         You carry this epic alone: one worktree, one branch, one pull request, and one commit \
         for each card. Take the cards below in this order, one at a time; do not skip ahead and \
         do not run two at once. Read a card in full with `rap --project \"{project}\" show \
         <id>` when you reach it.\n\n\
         {EXECUTION_COMMANDS}\n\n"
    ));
    for (index, card) in plan.cards.iter().enumerate() {
        text.push_str(&format!("{}. #{} {}\n", index + 1, card.id, card.title));
    }
    text.push('\n');
    text.push_str(plan.progress.trim_end());
    text.push('\n');
    text.push_str(&match &plan.mode {
        Mode::Subagents { .. } => with_subagents(project, epic_id),
        Mode::Sequential { reason } => each_card(project, reason),
    });
    if input.publish.is_on() {
        // The pull request waits on the last card of the run; its URL goes into that card.
        let last = plan.cards.last().map_or(0, |card| card.id);
        text.push_str(&publish(
            project,
            epic_id,
            last,
            input.publish == Publish::Merge,
        ));
    } else {
        text.push_str(
            "\n## When every card is committed\n\nDo not push or open a pull request; the board \
             does not publish this run. Say in one line that every card is committed, then \
             stop.\n",
        );
    }
    text
}

/// The rules of a session that starts one subagent for each card. The subagent's prompt is given
/// whole, so the parent has nothing to improvise and none of the work stays in its context.
fn with_subagents(project: &str, epic_id: &str) -> String {
    format!(
        "\n## For each card\n\n\
         Do not do a card's work yourself. For each card, in order, start one subagent (the \
         `Agent` tool in Claude Code, a spawned subagent in Codex) with the description \
         `Card #<id>: <title>` and the prompt below, with `<id>` filled in, and wait for its \
         reply before you start the next.\n\n\
         ```\n\
         You do board card #<id> of epic {epic_id} alone, in this worktree (your current \
         directory). Other cards are not yours.\n\
         1. Put the card in Doing and running: `rap --project \"{project}\" mv <id> doing \
         --actor ai` and `rap --project \"{project}\" state <id> running --actor ai`.\n\
         2. Read the card with `rap --project \"{project}\" show <id>` and do its work. Follow \
         the repository's own rules (AGENTS.md or CONTRIBUTING). {EXECUTION_COMMANDS}\n\
         3. Make one commit for the card, with a conventional commit message and without any \
         `#<number>` reference. Never push, open a pull request, merge, or change branches; the \
         parent session does that after every card.\n\
         4. The card is done when its commit exists. Check the acceptance conditions the work \
         meets with `rap --project \"{project}\" acceptance check <id> <AC-n>`, record the \
         commit in the card's history with `rap --project \"{project}\" history add <id> \
         --reason \"<commit and one line>\" --actor ai`, and move it to Done with `rap \
         --project \"{project}\" mv <id> done --actor ai`.\n\
         5. If you need a decision only the user can make, ask with `rap --project \"{project}\" \
         message ask` and wait for the answer.\n\
         6. Reply with at most five lines: `DONE <short commit id>` and what changed in one or two \
         sentences, or `FAILED: <reason>` when you could not finish the card.\n\
         ```\n\n\
         Keep only each subagent's short reply, one line per card, in your own notes. Do not \
         read back or repeat its work.\n\n\
         ## When a card cannot be finished\n\n\
         When a subagent replies `FAILED`, or a card needs a decision, stop there: do not start \
         the later cards. Record the reason in that card's history with `rap --project \"{project}\" \
         history add <id> --reason \"<why>\" --actor ai`, and end the turn with one line. The \
         user resumes this same session from the board.\n"
    )
}

fn each_card(project: &str, reason: &str) -> String {
    format!(
        "\n## For each card\n\n\
         This run does the cards itself, one after another in this one session, without \
         subagents: {reason}\n\n\
         1. Put the card in Doing and running: `rap --project \"{project}\" mv <id> doing \
         --actor ai` and `rap --project \"{project}\" state <id> running --actor ai`.\n\
         2. Do the work of this card only, in this worktree. Follow the repository's own rules \
         (AGENTS.md or CONTRIBUTING).\n\
         3. Make one commit for the card, with a conventional commit message and without any \
         `#<number>` reference. Do not push yet.\n\
         4. The card is done when its commit exists. Do not wait for CI or a merge. Check the \
         acceptance conditions that the work meets with `rap --project \"{project}\" acceptance \
         check <id> <AC-n>`, record the commit in the card's history with `rap --project \
         \"{project}\" history add <id> --reason \"<commit and one line>\" --actor ai`, and \
         move it to Done with `rap --project \"{project}\" mv <id> done --actor ai`.\n\
         5. Go on to the next card.\n\n\
         ## When a card cannot be finished\n\n\
         When a card fails, or needs a decision only the user can make, stop there: do not go on \
         to the later cards. For a decision, ask with `rap --project \"{project}\" message ask` \
         and wait for the answer. For a failure, record the reason in that card's history with \
         `rap --project \"{project}\" history add <id> --reason \"<why>\" --actor ai`, leave the \
         card where it is, and end the turn with one line. The user resumes this same session \
         from the board.\n"
    )
}

/// The publishing block. With `merge` the session merges the pull request once its checks pass
/// (Claude Code); without it (Codex) it pushes the worktree's own branch the way its sandbox
/// allows, opens the pull request, and leaves the merge to a person or the board, without
/// naming the merge command at all.
fn publish(project: &str, epic_id: &str, anchor: i64, merge: bool) -> String {
    let (push, head) = if merge {
        (
            "Push the branch. Never push to `main` or `master`, and never force-push.",
            "",
        )
    } else {
        (CODEX_PUSH, " --head <branch>")
    };
    let (finish, refused, finished) = if merge {
        (
            "4. When every required check passes, merge with a merge commit: `gh pr merge <number> \
             --merge`, or `--auto --merge` when it cannot merge yet. Never use `--admin` and never \
             skip a failing check."
                .to_owned(),
            "a `gh` command or the merge",
            "the pull request is merged",
        )
    } else {
        (
            format!(
                "4. Never merge the pull request, and never approve it; a person or the board \
                 merges it. When every required check passes, record that in the history of card \
                 #{anchor} with the pull request URL and finish."
            ),
            "or a `gh` command",
            "its pull request is open and every required check passes",
        )
    };
    format!(
        "\n## When every card is committed\n\n\
         Only now publish the branch, once for the whole epic.\n\n\
         1. {push}\n\
         2. Open one pull request with `gh pr create{head}` (not a draft, unless the repository's \
         rules say otherwise), titled and described as the repository's AGENTS.md or CONTRIBUTING \
         asks, with no `#<number>` references. Record its URL with `rap --project \"{project}\" \
         history add {anchor} --reason \"<PR URL>\" --actor ai`.\n\
         3. Wait for CI in the foreground of this turn: run `gh pr checks <number> --watch` as an \
         ordinary command (never in the background, and never end your turn while you wait; your \
         session closes when the turn ends). If it times out, run it again. {READ_CI_LOG} Make the \
         fix in a new commit on a card's behalf, push, and wait again. Rerun a plainly flaky job once with `gh run rerun \
         --failed`.\n\
         {finish}\n\
         5. If a push, {refused} is refused, or you cannot fix a failure after \
         5 rounds, or you have waited more than 3 hours, record the reason in the history of card \
         #{anchor} and stop. Do not loop.\n\n\
         Epic {epic_id} is finished when {finished}.\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan<'a>(cards: &'a [CardLine], mode: Mode) -> Plan<'a> {
        Plan {
            project: "Demo",
            epic_id: "RUN",
            epic_name: "Run it",
            epic_body: "Goal: do it.\n",
            cards,
            progress: "## Where the run stands\n\nProgress as recorded.\n",
            mode,
        }
    }

    fn sequential() -> Mode {
        Mode::Sequential {
            reason: "the tool cannot start subagents.".into(),
        }
    }

    fn cards() -> Vec<CardLine> {
        vec![
            CardLine {
                id: 10,
                title: "First".into(),
            },
            CardLine {
                id: 12,
                title: "Last".into(),
            },
        ]
    }

    fn input(resume: bool, publish: bool, notes: &[String]) -> BriefInput<'_> {
        BriefInput {
            resume,
            notes,
            publish: if publish {
                Publish::Merge
            } else {
                Publish::Off
            },
        }
    }

    #[test]
    fn a_codex_epic_run_opens_the_pull_request_but_never_merges() {
        let cards = cards();
        let text = brief(
            &plan(&cards, Mode::Subagents { codex: true }),
            &BriefInput {
                resume: false,
                notes: &[],
                publish: Publish::PullRequest,
            },
        );
        assert!(text.contains("git push origin HEAD:<branch>"));
        assert!(text.contains("gh pr create --head <branch>"));
        assert!(text.contains("Do not use `-u` or `--set-upstream`"));
        assert!(text.contains("Never merge the pull request"));
        assert!(text.contains("record that in the history of card #12"));
        assert!(!text.contains("gh pr merge"));
        assert!(!text.contains("--merge"));
        assert!(text.contains("Epic RUN is finished when its pull request is open"));
    }

    #[test]
    fn the_brief_lists_the_cards_in_order_with_one_commit_each() {
        let cards = cards();
        let text = brief(&plan(&cards, sequential()), &input(false, true, &[]));
        assert!(text.starts_with("# Epic RUN: Run it\n\nGoal: do it."));
        assert!(text.contains("1. #10 First\n2. #12 Last\n"));
        assert!(text.contains("one commit for each card"));
        assert!(text.contains("The card is done when its commit exists. Do not wait for CI"));
        assert!(text.contains("without subagents: the tool cannot start subagents."));
    }

    #[test]
    fn a_subagent_does_each_card_and_the_parent_keeps_only_its_summary() {
        let cards = cards();
        let text = brief(
            &plan(&cards, Mode::Subagents { codex: false }),
            &input(false, true, &[]),
        );
        assert!(text.contains("Do not do a card's work yourself."));
        assert!(text.contains("`Card #<id>: <title>`"));
        assert!(text.contains("Keep only each subagent's short reply, one line per card"));
        assert!(text.contains("Do not read back or repeat its work."));
        assert!(text.contains("Reply with at most five lines"));
        assert!(text.contains("the later cards. Record the reason"));
        assert!(!text.contains("without subagents"));
        // Only the parent publishes: the subagent's prompt forbids it and holds no such command.
        let prompt = text.split("```").nth(1).unwrap();
        assert!(prompt.contains("Never push, open a pull request, merge, or change branches"));
        assert!(!prompt.contains("gh pr") && !prompt.contains("push origin"));
        assert!(!prompt.contains("--merge"));
        let publishing = text.find("## When every card is committed").unwrap();
        assert!(text.find("gh pr merge").unwrap() > publishing);
    }

    #[test]
    fn only_a_codex_session_asks_the_scheduler_for_subagents() {
        let cards = cards();
        let codex = brief(
            &plan(&cards, Mode::Subagents { codex: true }),
            &input(false, false, &[]),
        );
        assert!(codex.starts_with(&format!("{SUBAGENTS_MARKER}\n# Epic RUN")));
        let claude = brief(
            &plan(&cards, Mode::Subagents { codex: false }),
            &input(false, false, &[]),
        );
        assert!(!claude.contains(SUBAGENTS_MARKER));
        let resumed = brief(
            &plan(&cards, Mode::Subagents { codex: true }),
            &input(true, false, &[]),
        );
        assert!(resumed.starts_with(SUBAGENTS_MARKER));
        let simple = brief(&plan(&cards, sequential()), &input(false, false, &[]));
        assert!(!simple.contains(SUBAGENTS_MARKER));
    }

    #[test]
    fn the_pull_request_comes_only_after_every_commit_and_only_when_publishing() {
        let cards = cards();
        let publishing = brief(&plan(&cards, sequential()), &input(false, true, &[]));
        let commit = publishing.find("Do not push yet.").unwrap();
        let pr = publishing.find("Open one pull request").unwrap();
        assert!(commit < pr);
        assert!(publishing.contains("gh pr checks <number> --watch"));
        assert!(publishing.contains(READ_CI_LOG));
        assert!(publishing.contains("`.rap-scratch/`"));
        assert!(publishing.contains("history add 12 --reason \"<PR URL>\""));
        let local = brief(&plan(&cards, sequential()), &input(false, false, &[]));
        assert!(!local.contains("gh pr create"));
        assert!(local.contains("Do not push or open a pull request"));
    }

    #[test]
    fn the_brief_carries_the_progress_it_was_given_after_the_cards() {
        let cards = cards();
        let text = brief(&plan(&cards, sequential()), &input(false, false, &[]));
        let list = text.find("2. #12 Last").unwrap();
        let progress = text
            .find("## Where the run stands\n\nProgress as recorded.")
            .unwrap();
        assert!(list < progress);
        let resumed = brief(&plan(&cards, sequential()), &input(true, false, &[]));
        assert!(resumed.contains("## Where the run stands"));
    }

    #[test]
    fn a_stop_names_what_to_do_and_a_resume_continues_the_same_run() {
        let cards = cards();
        let notes = vec!["Use the new API.".to_owned()];
        let text = brief(&plan(&cards, sequential()), &input(true, true, &notes));
        assert!(text.starts_with("Continue the run of epic RUN"));
        assert!(text.contains("### Note 1\n\nUse the new API."));
        assert!(text.contains("stop there: do not go on to the later cards"));
        assert!(text.contains("message ask"));
    }
}
