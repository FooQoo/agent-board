//! The first message of an epic's parent session: the epic, its cards in order, and the rules of
//! the run. One agent, one worktree, one branch, and one pull request carry the whole epic; each
//! card ends with one commit, and the pull request comes after the last commit.

use crate::server::api::card_session::BriefInput;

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
    /// The card whose run this session is; the board moved it to Doing before the first message.
    pub anchor: i64,
}

pub(crate) fn brief(plan: &Plan<'_>, input: &BriefInput<'_>) -> String {
    let Plan {
        project,
        epic_id,
        epic_name,
        ..
    } = plan;
    let mut text = if input.resume {
        format!(
            "Continue the run of epic {epic_id} from where you left off. Check what is already \
             done before you repeat any of it: `git log` on this branch shows the commits, and the \
             cards below that are Done are finished. The epic and the cards as they are now \
             follow; where they differ from what you remember, they win.\n\n"
        )
    } else {
        String::new()
    };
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
         <id>` when you reach it.\n\n"
    ));
    for (index, card) in plan.cards.iter().enumerate() {
        text.push_str(&format!("{}. #{} {}\n", index + 1, card.id, card.title));
    }
    text.push_str(&each_card(project, plan.anchor));
    if input.publish {
        text.push_str(&publish(project, epic_id, plan.anchor));
    } else {
        text.push_str(
            "\n## When every card is committed\n\nDo not push or open a pull request; the board \
             does not publish this run. Say in one line that every card is committed, then \
             stop.\n",
        );
    }
    text
}

fn each_card(project: &str, anchor: i64) -> String {
    format!(
        "\n## For each card\n\n\
         1. Put the card in Doing and running: `rap --project \"{project}\" mv <id> doing \
         --actor ai` and `rap --project \"{project}\" state <id> running --actor ai`. The board \
         already did it for card #{anchor}, the card of this session; skip it there.\n\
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

fn publish(project: &str, epic_id: &str, anchor: i64) -> String {
    format!(
        "\n## When every card is committed\n\n\
         Only now publish the branch, once for the whole epic.\n\n\
         1. Push the branch. Never push to `main` or `master`, and never force-push.\n\
         2. Open one pull request with `gh pr create` (not a draft, unless the repository's \
         rules say otherwise), titled and described as the repository's AGENTS.md or CONTRIBUTING \
         asks, with no `#<number>` references. Record its URL with `rap --project \"{project}\" \
         history add {anchor} --reason \"<PR URL>\" --actor ai`.\n\
         3. Wait for CI in the foreground of this turn: run `gh pr checks <number> --watch` as an \
         ordinary command (never in the background, and never end your turn while you wait; your \
         session closes when the turn ends). If it times out, run it again. When a check fails, \
         read the log with `gh run view <run> --log-failed`, fix the cause in a new commit on a \
         card's behalf, push, and wait again. Rerun a plainly flaky job once with `gh run rerun \
         --failed`.\n\
         4. When every required check passes, merge with a merge commit: `gh pr merge <number> \
         --merge`, or `--auto --merge` when it cannot merge yet. Never use `--admin` and never \
         skip a failing check.\n\
         5. If a push, a `gh` command or the merge is refused, or you cannot fix a failure after \
         5 rounds, or you have waited more than 3 hours, record the reason in the history of card \
         #{anchor} and stop. Do not loop.\n\n\
         Epic {epic_id} is finished when the pull request is merged.\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan<'a>(cards: &'a [CardLine]) -> Plan<'a> {
        Plan {
            project: "Demo",
            epic_id: "RUN",
            epic_name: "Run it",
            epic_body: "Goal: do it.\n",
            cards,
            anchor: 12,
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
            publish,
        }
    }

    #[test]
    fn the_brief_lists_the_cards_in_order_with_one_commit_each() {
        let cards = cards();
        let text = brief(&plan(&cards), &input(false, true, &[]));
        assert!(text.starts_with("# Epic RUN: Run it\n\nGoal: do it."));
        assert!(text.contains("1. #10 First\n2. #12 Last\n"));
        assert!(text.contains(
            "one commit \
            for each card"
        ));
        assert!(text.contains("The card is done when its commit exists. Do not wait for CI"));
        assert!(text.contains("skip it there"));
    }

    #[test]
    fn the_pull_request_comes_only_after_every_commit_and_only_when_publishing() {
        let cards = cards();
        let publishing = brief(&plan(&cards), &input(false, true, &[]));
        let commit = publishing.find("Do not push yet.").unwrap();
        let pr = publishing.find("Open one pull request").unwrap();
        assert!(commit < pr);
        assert!(publishing.contains("gh pr checks <number> --watch"));
        assert!(publishing.contains("history add 12 --reason \"<PR URL>\""));
        let local = brief(&plan(&cards), &input(false, false, &[]));
        assert!(!local.contains("gh pr create"));
        assert!(local.contains("Do not push or open a pull request"));
    }

    #[test]
    fn a_stop_names_what_to_do_and_a_resume_continues_the_same_run() {
        let cards = cards();
        let notes = vec!["Use the new API.".to_owned()];
        let text = brief(&plan(&cards), &input(true, true, &notes));
        assert!(text.starts_with("Continue the run of epic RUN"));
        assert!(text.contains("### Note 1\n\nUse the new API."));
        assert!(text.contains("stop there: do not go on to the later cards"));
        assert!(text.contains("message ask"));
    }
}
