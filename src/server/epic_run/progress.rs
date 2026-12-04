//! How far an epic's run has come, built from facts and never from a stored state: the acceptance
//! conditions that were checked, the results that were registered against the ones planned, the
//! state of the branch, and a summary of the earlier runs' log. The first instruction of the run
//! and the instruction of a resume in a new session both take it from here, so the agent is told
//! the same thing either way. A fact that cannot be read is reported as unknown; nothing is filled
//! in by guessing.

use super::branch::{Branch, Pushed};
use super::facts::{Card, Facts};
use crate::domain::Column;

/// A fact that could be read, or the reason it could not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fact<T> {
    Known(T),
    Unknown(String),
}

/// One card of the plan with what has been done on it.
#[derive(Debug, Clone)]
pub(crate) struct CardProgress {
    pub id: i64,
    pub title: String,
    pub lane: Column,
    pub card: Card,
}

/// The progress of an epic's run.
#[derive(Debug, Clone)]
pub(crate) struct Progress {
    /// Every card of the epic, in the order the epic sets.
    pub cards: Vec<CardProgress>,
    pub branch: Fact<Branch>,
    /// What the earlier runs did, from their log.
    pub log: Fact<String>,
    /// Whether the instruction carries the log: a new session after earlier runs needs it; the
    /// first run has none, and a resumed session holds it already.
    pub log_wanted: bool,
}

/// The progress of the run of `facts`, with the branch and the log as they were read.
pub(crate) fn build(
    facts: &Facts,
    branch: Fact<Branch>,
    log: Fact<String>,
    log_wanted: bool,
) -> Progress {
    let cards = facts
        .order
        .iter()
        .filter_map(|id| {
            let card = facts.cards.get(id)?;
            Some(CardProgress {
                id: *id,
                title: card.title.clone(),
                lane: card.lane,
                card: card.clone(),
            })
        })
        .collect();
    Progress {
        cards,
        branch,
        log,
        log_wanted,
    }
}

/// The most cards whose conditions and results the instruction lists in full; a big epic's other
/// cards are counted, so the instruction stays short.
const CARDS_IN_FULL: usize = 40;

fn lane_name(lane: Column) -> &'static str {
    match lane {
        Column::Backlog => "Backlog",
        Column::Todo => "Todo",
        Column::Doing => "Doing",
        Column::Done => "Done",
    }
}

fn card_lines(entry: &CardProgress, out: &mut String) {
    let card = &entry.card;
    let met = card.conditions.iter().filter(|c| c.done).count();
    out.push_str(&format!(
        "- #{} {} ({}): {met} of {} acceptance conditions checked, {} result(s) registered\n",
        entry.id,
        entry.title,
        lane_name(entry.lane),
        card.conditions.len(),
        card.results,
    ));
    for condition in &card.conditions {
        let mark = if condition.done { "x" } else { " " };
        out.push_str(&format!(
            "  - [{mark}] {}: {}\n",
            condition.id,
            condition.text.trim()
        ));
    }
    for plan in &card.plans {
        let kind = if plan.is_final {
            "final result"
        } else {
            "result"
        };
        let state = if plan.delivered {
            "registered"
        } else {
            "not registered yet"
        };
        out.push_str(&format!(
            "  - planned {kind} {}: {state}; {} (when: {})\n",
            plan.id,
            plan.content.trim(),
            plan.condition.trim()
        ));
    }
}

fn unknown_line(label: &str, reason: &str) -> String {
    format!("- {label}: unknown ({reason})\n")
}

fn fact_line<T>(label: &str, fact: &Fact<T>, show: impl Fn(&T) -> String) -> String {
    match fact {
        Fact::Known(value) => format!("- {label}: {}\n", show(value)),
        Fact::Unknown(reason) => unknown_line(label, reason),
    }
}

fn branch_lines(branch: &Branch, out: &mut String) {
    out.push_str(&format!(
        "Branch `{}`, cut from `{}`.\n\n",
        branch.name, branch.base
    ));
    out.push_str(&fact_line(
        "Commits since the base",
        &branch.commits,
        |lines| {
            if lines.is_empty() {
                "none".to_owned()
            } else {
                format!("{}\n    {}", lines.len(), lines.join("\n    "))
            }
        },
    ));
    out.push_str(&fact_line(
        "Uncommitted changes",
        &branch.uncommitted,
        |count| match count {
            0 => "none".to_owned(),
            count => format!("{count} file(s)"),
        },
    ));
    out.push_str(&fact_line(
        "Pushed",
        &branch.pushed,
        |pushed| match pushed {
            Pushed::Not => {
                "no, the remote has no such branch (as far as the last fetch knows)".to_owned()
            }
            Pushed::Ahead(count) => format!("{count} local commit(s) are not on the remote yet"),
            Pushed::Complete => "yes, the remote has every commit".to_owned(),
        },
    ));
    out.push_str(&fact_line(
        &format!("Behind `{}`", branch.base),
        &branch.behind_base,
        |count| match count {
            0 => "not behind (as far as the last fetch knows)".to_owned(),
            count => format!("{count} commit(s) of the base are not in the branch"),
        },
    ));
    out.push_str(&fact_line("Pull request", &branch.pr, |pr| match pr {
        None => "none yet".to_owned(),
        Some(pr) => format!("#{} {} ({})", pr.number, pr.state, pr.url),
    }));
}

/// The progress as the section of an instruction. It states only what was recorded or read.
pub(crate) fn render(progress: &Progress) -> String {
    let mut out = String::from(
        "## Where the run stands\n\nThis is built from what the board has recorded and from the \
         branch itself, not from anyone's memory; what could not be read says so. Where it differs \
         from what you remember, it wins.\n\n### The cards\n\n",
    );
    for entry in progress.cards.iter().take(CARDS_IN_FULL) {
        card_lines(entry, &mut out);
    }
    if progress.cards.len() > CARDS_IN_FULL {
        let rest = &progress.cards[CARDS_IN_FULL..];
        let done = rest.iter().filter(|c| c.lane == Column::Done).count();
        out.push_str(&format!(
            "- {} more card(s), not listed here ({done} of them Done); read one with `agboard show <id>`.\n",
            rest.len()
        ));
    }
    out.push_str("\n### The branch\n\n");
    match &progress.branch {
        Fact::Known(branch) => branch_lines(branch, &mut out),
        Fact::Unknown(reason) => out.push_str(&unknown_line("Branch", reason)),
    }
    if progress.log_wanted {
        out.push_str("\n### The earlier runs\n\n");
        match &progress.log {
            Fact::Known(log) => out.push_str(log.trim_end()),
            Fact::Unknown(reason) => out.push_str(&unknown_line("Their log", reason)),
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Assignee, CardFacts, RunState};
    use crate::server::epic_run::branch::Pr;
    use crate::server::epic_run::facts::{Condition, PlanLine};

    fn card(title: &str, lane: Column, done: &[bool], delivered: bool) -> Card {
        Card {
            title: title.into(),
            lane,
            human: false,
            draft: false,
            awaiting_answer: false,
            agent_id: None,
            state: CardFacts {
                assignee: Assignee::Ai,
                column: lane,
                draft: false,
                archived: false,
                awaiting_answer: false,
                acceptance_done: 0,
                acceptance_total: 0,
                stored: RunState::Idle,
                reported_at: None,
                last_activity: None,
            },
            conditions: done
                .iter()
                .enumerate()
                .map(|(index, done)| Condition {
                    id: format!("AC-{}", index + 1),
                    text: format!("It works {}.", index + 1),
                    done: *done,
                })
                .collect(),
            plans: vec![PlanLine {
                id: "RP-1".into(),
                content: "A short report".into(),
                condition: "when the pull request is merged".into(),
                is_final: true,
                delivered,
            }],
            results: usize::from(delivered),
        }
    }

    fn facts() -> Facts {
        Facts {
            name: "E".into(),
            body: String::new(),
            order: vec![10, 12],
            cards: [
                (10, card("First", Column::Done, &[true], true)),
                (12, card("Last", Column::Doing, &[true, false], false)),
            ]
            .into_iter()
            .collect(),
        }
    }

    fn branch() -> Branch {
        Branch {
            name: "agboard/e1-run-it".into(),
            base: "origin/main".into(),
            commits: Fact::Known(vec!["abc1234 feat: first".into()]),
            uncommitted: Fact::Known(0),
            pushed: Fact::Known(Pushed::Ahead(1)),
            behind_base: Fact::Known(2),
            pr: Fact::Known(Some(Pr {
                number: 5,
                url: "https://example.test/pr/5".into(),
                state: "OPEN".into(),
            })),
        }
    }

    #[test]
    fn the_progress_lists_each_card_with_its_conditions_and_planned_results() {
        let progress = build(
            &facts(),
            Fact::Known(branch()),
            Fact::Known("log".into()),
            true,
        );
        assert_eq!(progress.cards.len(), 2);
        let text = render(&progress);
        assert!(text.contains(
            "- #10 First (Done): 1 of 1 acceptance conditions checked, 1 result(s) registered"
        ));
        assert!(text.contains(
            "- #12 Last (Doing): 1 of 2 acceptance conditions checked, 0 result(s) registered"
        ));
        assert!(text.contains("  - [x] AC-1: It works 1."));
        assert!(text.contains("  - [ ] AC-2: It works 2."));
        assert!(text.contains("planned final result RP-1: registered; A short report"));
        assert!(text.contains("planned final result RP-1: not registered yet; A short report"));
        assert!(text.find("#10").unwrap() < text.find("#12").unwrap());
    }

    #[test]
    fn a_big_epic_lists_its_first_cards_in_full_and_counts_the_rest() {
        let mut big = facts();
        for id in 100..160 {
            big.order.push(id);
            big.cards
                .insert(id, card("More", Column::Todo, &[false], false));
        }
        let text = render(&build(
            &big,
            Fact::Known(branch()),
            Fact::Known("log".into()),
            false,
        ));
        // 2 cards of the plan and 38 more are in full; the other 22 are counted.
        assert!(text.contains("- #137 More (Todo)"));
        assert!(!text.contains("- #138 More (Todo)"));
        assert!(text.contains("- 22 more card(s), not listed here (0 of them Done)"));
    }

    #[test]
    fn the_branch_facts_say_commits_push_distance_from_the_base_and_the_pull_request() {
        let text = render(&build(
            &facts(),
            Fact::Known(branch()),
            Fact::Known("log".into()),
            false,
        ));
        assert!(text.contains("Branch `agboard/e1-run-it`, cut from `origin/main`."));
        assert!(text.contains("- Commits since the base: 1\n    abc1234 feat: first"));
        assert!(text.contains("- Uncommitted changes: none"));
        assert!(text.contains("- Pushed: 1 local commit(s) are not on the remote yet"));
        assert!(
            text.contains("- Behind `origin/main`: 2 commit(s) of the base are not in the branch")
        );
        assert!(text.contains("- Pull request: #5 OPEN (https://example.test/pr/5)"));
        // A first run has no earlier runs to describe.
        assert!(!text.contains("The earlier runs"));
    }

    #[test]
    fn what_cannot_be_read_is_unknown_and_never_guessed() {
        let mut broken = branch();
        broken.commits = Fact::Unknown("git could not list the commits".into());
        broken.pr = Fact::Unknown("the GitHub CLI is not available".into());
        let text = render(&build(
            &facts(),
            Fact::Known(broken),
            Fact::Unknown("no run log was found".into()),
            true,
        ));
        assert!(
            text.contains("- Commits since the base: unknown (git could not list the commits)")
        );
        assert!(text.contains("- Pull request: unknown (the GitHub CLI is not available)"));
        assert!(text.contains("- Their log: unknown (no run log was found)"));
        let none = render(&build(
            &facts(),
            Fact::Unknown("the epic has no worktree yet".into()),
            Fact::Unknown("no run log was found".into()),
            false,
        ));
        assert!(none.contains("- Branch: unknown (the epic has no worktree yet)"));
    }
}
