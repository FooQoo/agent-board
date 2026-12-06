//! The short note a resumed run starts with, so that it does not stop at the same place again.
//!
//! The note follows the reason the run state derived for the stop (`RunReason`): a denied
//! operation is named together with what the session may do, an unmet acceptance condition is
//! listed, and a stall asks for a progress report. A resume that changes the agent (a usage
//! limit or a sign-in, see `recovery`) says why. The note is put before the first message of the
//! run and, as one line, into the card's history.

use crate::business::store::model::TaskView;
use crate::domain::{ProjectId, RunReason};
use crate::runtime::execution::claude_policy::CLAUDE_EXECUTION_ALLOWED_TOOLS;
use crate::runtime::scheduler::Provider;
use crate::server::AppState;

/// Why a run recovers an earlier one without a person asking for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Recovery {
    /// The same agent resumes the saved session: the `attempt`-th of at most `limit`.
    Retry { attempt: u32, limit: u32 },
    /// Another agent takes the run over, because `from` reached its usage limit or needs a
    /// sign-in (`reason`).
    Switch {
        from: String,
        to: String,
        reason: RunReason,
    },
}

/// What a resumed run is told about why the earlier one stopped, and the card's history line
/// that says the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResumeNote {
    /// The text put before the first message of the run.
    pub agent: String,
    /// The line added to the card's history, in English and in Japanese.
    pub english: String,
    pub japanese: String,
    /// The line says why a new session starts, so the card's history needs no second line for it.
    pub replaces_fresh: bool,
}

/// What the run state says about the stop that is resumed.
#[derive(Debug, Default)]
pub(crate) struct Stop<'a> {
    pub reason: Option<RunReason>,
    /// The operations a denied run was refused, joined.
    pub detail: Option<&'a str>,
    /// The acceptance conditions not yet met: their IDs and texts.
    pub unmet: &'a [(String, String)],
}

/// The note for the run about to start for `task` with `provider`, from the state the last
/// sweep derived.
pub(crate) fn note_for(
    state: &AppState,
    project: &ProjectId,
    task: &TaskView,
    provider: Provider,
    recovery: Option<&Recovery>,
) -> Option<ResumeNote> {
    let info = state
        .run_states
        .project(project.as_str())
        .cards
        .get(&task.id)
        .cloned();
    let unmet: Vec<(String, String)> = task
        .acceptance
        .iter()
        .filter(|item| !item.done)
        .map(|item| (item.id.clone(), item.text.clone()))
        .collect();
    let stop = Stop {
        reason: info.as_ref().and_then(|info| info.reason),
        detail: info.as_ref().and_then(|info| info.detail.as_deref()),
        unmet: &unmet,
    };
    build(&stop, provider, recovery)
}

/// The note, or `None` when the stop needs none and nothing recovers it.
pub(crate) fn build(
    stop: &Stop<'_>,
    provider: Provider,
    recovery: Option<&Recovery>,
) -> Option<ResumeNote> {
    let because = because(stop, provider);
    match recovery {
        None => because.map(|(agent, english, japanese)| ResumeNote {
            agent,
            english,
            japanese,
            replaces_fresh: false,
        }),
        Some(Recovery::Retry { attempt, limit }) => {
            let (label_en, label_ja) = label(stop.reason);
            let agent = because.map_or_else(
                || {
                    format!(
                        "## Why the last run stopped\n\nThe last run stopped before the work was done ({label_en}). It was resumed automatically; continue from where it stopped.\n"
                    )
                },
                |(agent, _, _)| agent,
            );
            Some(ResumeNote {
                agent,
                english: format!(
                    "Retried automatically after the run stopped ({label_en}), attempt {attempt} of {limit}."
                ),
                japanese: format!(
                    "実行が止まった({label_ja})ため、自動で再試行しました(最大 {limit} 回のうち {attempt} 回目)。"
                ),
                replaces_fresh: false,
            })
        }
        Some(Recovery::Switch { from, to, reason }) => {
            let (why_en, why_ja) = switch_label(*reason);
            let mut agent = format!(
                "## Why the agent changed\n\nThe earlier agent ({from}) {why_en}, so you ({to}) took the card over. Your session is new: what the earlier runs did follows. Continue in the same worktree.\n"
            );
            if let Some((text, _, _)) = because {
                agent.push('\n');
                agent.push_str(&text);
            }
            Some(ResumeNote {
                agent,
                english: format!(
                    "{from} {why_en}, so the run continues with {to} in a new session, in the same worktree."
                ),
                japanese: format!(
                    "{from} が{why_ja}ため、{to} に振り替えて、同じ worktree の新しいセッションで続けます。"
                ),
                replaces_fresh: true,
            })
        }
    }
}

/// The note that follows from the reason of the stop: the agent's text and the history line in
/// both languages.
fn because(stop: &Stop<'_>, provider: Provider) -> Option<(String, String, String)> {
    match stop.reason? {
        RunReason::Denied => {
            let denied = stop.detail.filter(|text| !text.is_empty())?;
            let allowed = allowed(provider);
            Some((
                format!(
                    "## Why the last run stopped\n\nThe last run stopped after the provider denied these operations: {denied}.\nDo not try them again: reach the goal another way, or ask the person with `agboard message ask` if it cannot be done without them.\n\nThis session may run: {allowed}.\n"
                ),
                format!(
                    "The run stopped after these operations were denied: {denied}. The resume tells the agent what is allowed."
                ),
                format!(
                    "拒否された操作({denied})で止まったため、許可されている操作を伝えて再開します。"
                ),
            ))
        }
        RunReason::EndedUnmet if !stop.unmet.is_empty() => {
            let mut list = String::new();
            for (id, text) in stop.unmet {
                list.push_str(&format!("- {id}: {}\n", text.trim()));
            }
            let ids: Vec<&str> = stop.unmet.iter().map(|(id, _)| id.as_str()).collect();
            let ids = ids.join(", ");
            Some((
                format!(
                    "## Why the last run stopped\n\nThe last run ended, but these acceptance conditions are not met yet:\n\n{list}\nMeet each one and check it with `agboard acceptance check`. If a remaining condition needs a person (a merge, a review, a decision), do not do it yourself: ask the person with `agboard message ask`.\n"
                ),
                format!("The run ended with acceptance conditions unmet ({ids}). The resume names them."),
                format!("受け入れ条件({ids})が未達のまま終わったため、未達の条件を伝えて再開します。"),
            ))
        }
        RunReason::Stalled => Some((
            "## Why the last run stopped\n\nThe last run recorded nothing for a while. Report your progress first: write what you have confirmed so far, or what blocks you, with `agboard history add`. Then continue.\n".to_owned(),
            "The run recorded nothing for a while. The resume asks the agent to report its progress.".to_owned(),
            "しばらく何も記録されなかったため、進み具合を報告するよう伝えて再開します。".to_owned(),
        )),
        _ => None,
    }
}

/// What a session of `provider` may run, for the note of a denied run.
fn allowed(provider: Provider) -> String {
    match provider {
        Provider::ClaudeCode => CLAUDE_EXECUTION_ALLOWED_TOOLS
            .iter()
            .map(|tool| format!("`{tool}`"))
            .collect::<Vec<_>>()
            .join(", "),
        _ => {
            "the `agboard` commands, the project's verification tools, and local commits".to_owned()
        }
    }
}

/// The reason of the stop in a few words, for the history line of an automatic retry.
fn label(reason: Option<RunReason>) -> (&'static str, &'static str) {
    match reason {
        Some(RunReason::Stalled) => (
            "it recorded nothing for a while",
            "しばらく何も記録されなかった",
        ),
        Some(RunReason::Denied) => ("an operation was denied", "操作が拒否された"),
        Some(RunReason::EndedUnmet) => (
            "it ended with acceptance conditions unmet",
            "受け入れ条件が未達のまま終わった",
        ),
        _ => ("the run failed", "実行が失敗した"),
    }
}

/// Why the agent changed, for the note and the history line.
fn switch_label(reason: RunReason) -> (&'static str, &'static str) {
    match reason {
        RunReason::AuthRequired => ("needs to be signed in", "サインインが必要になった"),
        _ => ("reached its usage limit", "使用量の上限に達した"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn denied() -> Stop<'static> {
        Stop {
            reason: Some(RunReason::Denied),
            detail: Some("Bash(rm -rf build)"),
            unmet: &[],
        }
    }

    #[test]
    fn a_denied_run_is_told_what_was_denied_and_what_is_allowed() {
        let note = build(&denied(), Provider::ClaudeCode, None).unwrap();
        assert!(note.agent.contains("Bash(rm -rf build)"), "{}", note.agent);
        assert!(note.agent.contains("`Bash(cargo:*)`"), "{}", note.agent);
        assert!(note.english.contains("Bash(rm -rf build)"));
        assert!(!note.replaces_fresh);
        let other = build(&denied(), Provider::Codex, None).unwrap();
        assert!(other.agent.contains("local commits"), "{}", other.agent);
    }

    #[test]
    fn an_unmet_run_lists_the_conditions() {
        let unmet = vec![("AC-2".to_owned(), "It is documented.".to_owned())];
        let stop = Stop {
            reason: Some(RunReason::EndedUnmet),
            detail: None,
            unmet: &unmet,
        };
        let note = build(&stop, Provider::Codex, None).unwrap();
        assert!(note.agent.contains("- AC-2: It is documented."));
        assert!(note.agent.contains("not met yet"));
        assert!(note.agent.contains("needs a person"));
        assert!(note.agent.contains("`agboard message ask`"));
        assert!(note.english.contains("AC-2"));
        // Nothing is unmet, so there is nothing to name.
        let none = Stop {
            reason: Some(RunReason::EndedUnmet),
            ..Stop::default()
        };
        assert!(build(&none, Provider::Codex, None).is_none());
    }

    #[test]
    fn a_stalled_run_is_asked_for_a_progress_report() {
        let stop = Stop {
            reason: Some(RunReason::Stalled),
            ..Stop::default()
        };
        let note = build(&stop, Provider::Codex, None).unwrap();
        assert!(note.agent.contains("Report your progress"));
        assert!(note.japanese.contains("進み具合"));
    }

    #[test]
    fn other_stops_need_no_note_unless_a_recovery_says_why() {
        let failed = Stop {
            reason: Some(RunReason::Failed),
            ..Stop::default()
        };
        assert!(build(&failed, Provider::Codex, None).is_none());
        let retry = Recovery::Retry {
            attempt: 2,
            limit: 3,
        };
        let note = build(&failed, Provider::Codex, Some(&retry)).unwrap();
        assert!(note.english.contains("attempt 2 of 3"), "{}", note.english);
        assert!(note.agent.contains("resumed automatically"));
    }

    #[test]
    fn a_switch_says_why_the_agent_changed_in_one_line() {
        let switch = Recovery::Switch {
            from: "A-1".into(),
            to: "A-2".into(),
            reason: RunReason::RateLimited,
        };
        let stop = Stop {
            reason: Some(RunReason::RateLimited),
            ..Stop::default()
        };
        let note = build(&stop, Provider::Codex, Some(&switch)).unwrap();
        assert!(note.agent.contains("A-1"), "{}", note.agent);
        assert!(note.agent.contains("usage limit"), "{}", note.agent);
        assert_eq!(
            note.english,
            "A-1 reached its usage limit, so the run continues with A-2 in a new session, in the same worktree."
        );
        assert!(note.replaces_fresh);
        let sign_in = Recovery::Switch {
            from: "A-1".into(),
            to: "A-2".into(),
            reason: RunReason::AuthRequired,
        };
        let note = build(&stop, Provider::Codex, Some(&sign_in)).unwrap();
        assert!(note.english.contains("needs to be signed in"));
    }
}
