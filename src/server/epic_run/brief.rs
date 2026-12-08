//! The first message of an epic's run: the epic, the plan (its cards, their acceptance conditions,
//! their planned results, and the order), where the run stands, and the few rules that hold
//! whatever the method. The agent chooses the method: it may do the cards itself or hand some to
//! subagents, and the board asks for neither a commit for each card nor a fixed order beyond the
//! plan. A run that continues gets the same plan and the progress as it is then.

use crate::server::runs::publish::{CODEX_PUSH, Publish, READ_CI_LOG};
use crate::server::runs::session::BriefInput;
use crate::system::execution::SUBAGENTS_MARKER;
use crate::system::runs::turn_context::EXECUTION_COMMANDS;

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
    /// A message a person sent along with this start.
    pub note: Option<&'a str>,
    /// The answers a person gave to questions the run asked.
    pub answers: Option<&'a str>,
    /// A Codex session, which turns its subagents on when the message starts with their marker;
    /// whether it uses them is its own decision.
    pub codex: bool,
}

pub(crate) fn brief(plan: &Plan<'_>, input: &BriefInput<'_>) -> String {
    let Plan {
        project,
        epic_id,
        epic_name,
        ..
    } = plan;
    let mut text = if plan.codex {
        format!("{SUBAGENTS_MARKER}\n")
    } else {
        String::new()
    };
    if input.resume {
        text.push_str(&format!(
            "Continue the run of epic {epic_id} from where you left off. The plan and where the \
             run stands follow as they are now; where they differ from what you remember, they \
             win.\n\n"
        ));
    }
    text.push_str(&format!(
        "# Epic {epic_id}: {epic_name}\n\n{}\n\n",
        plan.epic_body.trim()
    ));
    let notes: Vec<&str> = plan
        .note
        .into_iter()
        .chain(input.notes.iter().map(String::as_str))
        .collect();
    if !notes.is_empty() {
        text.push_str("## Notes from the user\n\nFollow them.\n\n");
        for (index, note) in notes.iter().enumerate() {
            text.push_str(&format!("### Note {}\n\n{}\n\n", index + 1, note.trim()));
        }
    }
    if let Some(answers) = plan.answers {
        text.push_str(&format!(
            "## Answers to your questions\n\nThe person answered questions you asked. Continue with these answers.\n\n{}\n\n",
            answers.trim()
        ));
    }
    text.push_str(&format!(
        "---\n\n## The plan\n\n\
         You carry this epic in this one session, in its own worktree and branch, which stay \
         with the epic until it is done. The cards still to do follow, in the order the epic \
         sets. Follow the plan; when you have to leave its order (a card is blocked, or two \
         cards go better together), do it and tell the user with a notice \
         (`agboard --project \"{project}\" message ask --no-wait`). Read a card in full with \
         `agboard --project \"{project}\" show <id>` when you reach it, and follow the repository's \
         own rules (AGENTS.md or CONTRIBUTING).\n\n\
         The board moved the first card to Doing when it started this session. When you take up \
         a card that is still in Todo, move it to Doing first with `agboard --project \
         \"{project}\" mv <id> doing`; leave the cards you have not reached in Todo. The board \
         shows a card in Doing as running for as long as this run goes on, so do not set its \
         state yourself.\n\n\
         {EXECUTION_COMMANDS}\n\n"
    ));
    for (index, card) in plan.cards.iter().enumerate() {
        text.push_str(&format!("{}. #{} {}\n", index + 1, card.id, card.title));
    }
    text.push('\n');
    text.push_str(plan.progress.trim_end());
    text.push_str("\n\n");
    text.push_str(&method(project));
    text.push_str(&checkpoints(input.publish));
    text.push_str(&ending(input.publish, project, epic_id));
    text
}

/// What the run leaves to the agent, and how each card ends.
fn method(project: &str) -> String {
    format!(
        "## The method is yours\n\n\
         Do the cards yourself, one after another, or hand some to subagents when that keeps \
         your own context small; commit as the work calls for. The board asks for no subagent, \
         no commit for each card, and no order beyond the plan.\n\n\
         ## Each card ends by its planned results\n\n\
         Every card lists the results it plans to deliver (`resultPlans`) and its acceptance \
         conditions. A card is done when they are, not at a commit.\n\n\
         1. Deliver each planned result when its condition is reached, with \
         `agboard --project \"{project}\" result add <id> --plan RP-<n> --summary \"<what was made, \
         in the user's words>\"`.\n\
         2. Check each acceptance condition you have met and verified with \
         `agboard --project \"{project}\" acceptance check <id> <AC-n>`.\n\
         3. Register the card's final result with `agboard --project \"{project}\" result add <id> \
         --final --summary \"<1 to 3 lines: what was made, in the user's words>\"`. If an \
         acceptance condition is still unmet, the board holds the final result and asks the \
         person; do not work around it.\n\
         4. The card completes by itself once its final result is recorded and every planned \
         result is delivered. Do not move it to Done yourself.\n\
         5. When a card needs a decision only the user can make, ask with `agboard --project \
         \"{project}\" message ask` and wait for the answer. When a card cannot be finished, \
         record why with `agboard --project \"{project}\" history add <id> --reason \"<why>\" \
         --actor ai`, and end the turn with one line; the user continues this same run from the \
         board.\n\n"
    )
}

/// What to do at each checkpoint: a card's acceptance conditions checked, or a result registered.
fn checkpoints(publish: Publish) -> String {
    let mut text = String::from(
        "## At each checkpoint\n\n\
         A checkpoint is a point where a card's acceptance conditions are checked or one of its \
         results is registered. Do it just before you check the last condition of a card or \
         register its final result, and again after each other result you register. The final \
         result of the last card completes the epic, and the board then ends this session \
         within seconds, so for the last card the commit, the push, and the merge of `main` \
         must be done before you register its final result. At each checkpoint:\n\n\
         1. Commit what is done, with a conventional commit message and without any issue or \
         pull request number.\n",
    );
    match publish {
        Publish::Off => text.push_str(
            "2. Do not push or open a pull request: the board does not publish this run.\n\n",
        ),
        Publish::Merge => text.push_str(
            "2. Push the branch. Never push to `main` or `master`, and never force-push.\n\
             3. Merge the latest `main` into the branch (`git fetch origin`, then `git merge \
             origin/main`), resolve any conflict, run the repository's own checks, and push \
             again. Merge; do not rebase.\n\n",
        ),
        Publish::PullRequest => text.push_str(&format!(
            "2. {CODEX_PUSH}\n\
             3. Merge the latest `main` into the branch (`git fetch origin`, then `git merge \
             origin/main`), resolve any conflict, run the repository's own checks, and push \
             again the same way. Merge; do not rebase.\n\n"
        )),
    }
    text
}

/// How the run ends: by the planned results, with a pull request only when a plan names one.
fn ending(publish: Publish, project: &str, epic_id: &str) -> String {
    let mut text = format!(
        "## How the run ends\n\n\
         Epic {epic_id} is finished when every card is. Like a single card, it ends by its \
         planned results: whether a pull request is part of the work is in them, and the board \
         does not look for one. After the last card's final result, stop.\n\n"
    );
    if !publish.is_on() {
        return text;
    }
    let (head, merge, rule, refused) = if publish == Publish::Merge {
        (
            "",
            "5. When every required check passes, merge with a merge commit: `gh pr merge \
             <number> --merge`, or `--auto --merge` when it cannot merge yet. Never use `--admin` \
             and never skip a failing check. Keep watching until the pull request is MERGED \
             (`gh pr view <number> --json state`).",
            "Only when a planned result says a pull request is opened or merged, open one for the \
             epic's branch, once for the whole epic, and register that result after you have \
             confirmed it.",
            "a push, a `gh` command, or the merge is refused",
        )
    } else {
        (
            " --head <branch>",
            "5. Never merge the pull request, and never approve it; a person or the board merges \
             it. When every required check passes, register the result that says it is open.",
            "Only when a planned result says a pull request is opened, open one for the epic's \
             branch, once for the whole epic, and register that result after you have confirmed \
             it.",
            "a push or a `gh` command is refused",
        )
    };
    text.push_str(&format!(
        "## If a planned result is a pull request\n\n\
         {rule}\n\n\
         1. Push the branch as at a checkpoint.\n\
         2. Open the pull request with `gh pr create{head}` (not a draft, unless the repository's \
         rules say otherwise), titled and described as the repository's AGENTS.md or CONTRIBUTING \
         asks, without issue or pull request numbers. Record its URL with `agboard --project \"{project}\" \
         history add <id> --reason \"<PR URL>\" --actor ai` on the card whose plan it is.\n\
         3. Wait for CI in the foreground of this turn: run `gh pr checks <number> --watch` as an \
         ordinary command (never in the background, and never end your turn while you wait; your \
         session closes when the turn ends). If it times out, run it again. {READ_CI_LOG} Make \
         the fix in a new commit, push, and wait again. Rerun a plainly flaky job once with `gh \
         run rerun --failed`.\n\
         4. If the pull request conflicts because other work was merged, merge `origin/main` into \
         the branch, push, and wait for CI again.\n\
         {merge}\n\
         6. If {refused}, or you cannot fix a failure after 5 rounds, or you have waited more than \
         3 hours, record the reason in the history of that card and stop. Do not loop.\n"
    ));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan<'a>(cards: &'a [CardLine], codex: bool, note: Option<&'a str>) -> Plan<'a> {
        Plan {
            project: "Demo",
            epic_id: "RUN",
            epic_name: "Run it",
            epic_body: "Goal: do it.\n",
            cards,
            progress: "## Where the run stands\n\nProgress as recorded.\n",
            note,
            answers: None,
            codex,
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

    fn input(resume: bool, publish: Publish, notes: &[String]) -> BriefInput<'_> {
        BriefInput {
            resume,
            notes,
            publish,
        }
    }

    #[test]
    fn the_brief_gives_the_plan_and_the_progress_and_leaves_the_method_to_the_agent() {
        let cards = cards();
        let text = brief(
            &plan(&cards, false, None),
            &input(false, Publish::Merge, &[]),
        );
        assert!(text.starts_with("# Epic RUN: Run it\n\nGoal: do it."));
        let list = text.find("1. #10 First\n2. #12 Last\n").unwrap();
        let progress = text
            .find("## Where the run stands\n\nProgress as recorded.")
            .unwrap();
        assert!(list < progress);
        assert!(text.contains("## The method is yours"));
        assert!(text.contains("The board asks for no subagent, no commit for each card"));
        // Nothing forces a subagent, a commit for a card, or the order.
        for forced in [
            "Do not do a card's work yourself",
            "one commit for each card",
            "do not skip ahead",
            "Do not wait for CI",
        ] {
            assert!(!text.contains(forced), "{forced}");
        }
        assert!(text.contains("Follow the plan; when you have to leave its order"));
        assert!(text.contains("message ask --no-wait"));
    }

    #[test]
    fn the_session_moves_each_card_it_takes_up_to_doing_and_leaves_the_state_to_the_board() {
        let cards = cards();
        let text = brief(&plan(&cards, false, None), &input(false, Publish::Off, &[]));
        assert!(text.contains("The board moved the first card to Doing"));
        assert!(text.contains("agboard --project \"Demo\" mv <id> doing"));
        assert!(text.contains("leave the cards you have not reached in Todo"));
        assert!(text.contains("do not set its state yourself"));
        assert!(!text.contains("state <id> running"));
    }

    #[test]
    fn the_last_commit_and_push_come_before_the_final_result_of_the_last_card() {
        let cards = cards();
        let text = brief(
            &plan(&cards, false, None),
            &input(false, Publish::Merge, &[]),
        );
        assert!(text.contains("must be done before you register its final result"));
        assert!(!text.contains("#<number>"));
    }

    #[test]
    fn each_card_ends_by_its_planned_results_and_the_board_completes_it() {
        let cards = cards();
        let text = brief(&plan(&cards, false, None), &input(false, Publish::Off, &[]));
        assert!(text.contains("result add <id> --plan RP-<n>"));
        assert!(text.contains("acceptance check <id> <AC-n>"));
        assert!(text.contains("result add <id> --final"));
        assert!(text.contains("Do not move it to Done yourself."));
        assert!(!text.contains("mv <id> done"));
        assert!(text.contains("## How the run ends"));
        assert!(text.contains("it ends by its planned results"));
    }

    #[test]
    fn the_branch_is_pushed_and_main_merged_in_at_each_checkpoint() {
        let cards = cards();
        let text = brief(
            &plan(&cards, false, None),
            &input(false, Publish::Merge, &[]),
        );
        let at = text.find("## At each checkpoint").unwrap();
        let checkpoint = &text[at..];
        assert!(checkpoint.contains("1. Commit what is done"));
        assert!(checkpoint.contains("2. Push the branch."));
        assert!(checkpoint.contains("git merge origin/main"));
        assert!(checkpoint.contains("do not rebase"));
        let codex = brief(
            &plan(&cards, true, None),
            &input(false, Publish::PullRequest, &[]),
        );
        assert!(codex.contains("git push origin HEAD:<branch>"));
        assert!(codex.contains("git merge origin/main"));
        let local = brief(&plan(&cards, false, None), &input(false, Publish::Off, &[]));
        assert!(local.contains("the board does not publish this run"));
        assert!(!local.contains("git merge origin/main"));
    }

    #[test]
    fn a_pull_request_is_part_of_the_run_only_when_a_planned_result_says_so() {
        let cards = cards();
        let merging = brief(
            &plan(&cards, false, None),
            &input(false, Publish::Merge, &[]),
        );
        assert!(merging.contains("## If a planned result is a pull request"));
        assert!(
            merging.contains("Only when a planned result says a pull request is opened or merged")
        );
        assert!(merging.contains("gh pr checks <number> --watch"));
        assert!(merging.contains(READ_CI_LOG));
        assert!(merging.contains("gh pr merge <number> --merge"));
        assert!(merging.contains("`.agboard-scratch/`"));
        let codex = brief(
            &plan(&cards, true, None),
            &input(false, Publish::PullRequest, &[]),
        );
        assert!(codex.contains("gh pr create --head <branch>"));
        assert!(codex.contains("Never merge the pull request"));
        assert!(!codex.contains("gh pr merge"));
        let local = brief(&plan(&cards, false, None), &input(false, Publish::Off, &[]));
        assert!(!local.contains("gh pr create"));
    }

    #[test]
    fn only_a_codex_session_asks_the_scheduler_for_subagents() {
        let cards = cards();
        let codex = brief(&plan(&cards, true, None), &input(false, Publish::Off, &[]));
        assert!(codex.starts_with(&format!("{SUBAGENTS_MARKER}\n# Epic RUN")));
        let claude = brief(&plan(&cards, false, None), &input(false, Publish::Off, &[]));
        assert!(!claude.contains(SUBAGENTS_MARKER));
        let resumed = brief(&plan(&cards, true, None), &input(true, Publish::Off, &[]));
        assert!(resumed.starts_with(SUBAGENTS_MARKER));
    }

    #[test]
    fn a_continued_run_gets_the_same_plan_and_the_notes_in_order() {
        let cards = cards();
        let notes = vec!["Use the new API.".to_owned()];
        let text = brief(
            &plan(&cards, false, Some("Mind the budget.")),
            &input(true, Publish::Merge, &notes),
        );
        assert!(text.starts_with("Continue the run of epic RUN"));
        assert!(text.contains("### Note 1\n\nMind the budget."));
        assert!(text.contains("### Note 2\n\nUse the new API."));
        assert!(text.contains("1. #10 First\n2. #12 Last\n"));
        assert!(text.contains("## Where the run stands"));
        assert!(text.contains("message ask"));
    }

    #[test]
    fn answers_have_their_own_heading() {
        let cards = cards();
        let mut with = plan(&cards, false, None);
        with.answers = Some("### Q-4: Which?\n\nChoice: Card (`card`)");
        let text = brief(&with, &input(true, Publish::Merge, &[]));
        assert!(text.contains("## Answers to your questions"), "{text}");
        assert!(text.contains("### Q-4: Which?"), "{text}");
        assert!(!text.contains("## Notes from the user"), "{text}");
    }
}
