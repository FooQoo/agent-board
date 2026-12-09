//! The question the board raises when automatic recovery gives up: a run that kept failing,
//! stalling, being denied an operation, or ending with its conditions unmet, or a usage limit or
//! a missing sign-in that no other agent can take over. It is asked in the person's terms (what
//! cannot move on and why), with the actions that follow from the answer: resume with the same
//! agent, resume with another agent, or stop. It is a decision like any other, so it notifies and
//! is held while sleep mode is on, and the card waits on it until it is answered.

use super::step::Step;
use crate::business::decisions::record::QuestionKind;
use crate::business::decisions::{AskInput, AskQuestion};
use crate::business::store::FileStore;
use crate::business::store::model::Choice;
use crate::domain::RunReason;
use crate::foundation::lang::Lang;
use crate::server::store::refresh_index;
use crate::system::mode::ModeKind;

/// The choice that resumes the run with the agent that ran it.
pub(super) const RESUME_SAME: &str = "resume-same";
/// The prefix of the choices that resume the run with another agent: `resume-A-2`.
pub(super) const RESUME_PREFIX: &str = "resume-";
/// The choice that leaves the run stopped.
pub(super) const STOP: &str = "stop";
/// Whether the choice IDs of a question are those of the recovery question. The board forgets
/// which question it raised once it is answered, so the question is also known by its choices.
pub(in crate::server) fn is_recovery_choices(ids: &[&str]) -> bool {
    ids.contains(&RESUME_SAME) && ids.contains(&STOP)
}
/// The most other agents the question offers, so it keeps within the choices a question may have.
const MAX_OTHERS: usize = 7;

impl Step<'_> {
    /// Raises the question once; a card that has one already, or that cannot take it, is left.
    pub(super) fn raise_question(&self, files: &FileStore, agent: &str) {
        if self.card.task.awaiting_answer {
            return;
        }
        let project = &self.card.project;
        if let Some(raised) = self.row("raised") {
            // A question that is still open stands. One that was answered stands for this stop
            // too while its action runs: the person decided, and a second question would ask the
            // same again. A question that was withdrawn, or answered before the run stopped
            // again, is forgotten, so this stop raises a new one.
            let id = raised.question_id.as_str();
            let Ok(question) = files.question(project, id) else {
                let _ = self
                    .state
                    .runtime
                    .store
                    .clear_raised(project.as_str(), &self.owner);
                return self.ask(files, agent);
            };
            let reply = question.reply.as_ref();
            match super::policy::raised(
                question.status,
                reply.map(|reply| reply.at.timestamp()),
                self.card.info.since.map(|at| at.timestamp()),
                super::answers::acting(project, id),
                self.now,
                super::policy::answer_grace(),
            ) {
                super::policy::Raised::Waiting | super::policy::Raised::Answering => return,
                super::policy::Raised::Lost => {
                    if let Some(choice) = reply.and_then(|reply| reply.choice_id.as_deref()) {
                        eprintln!(
                            "recovery: acting on the answer to {id} for {}, which was not acted on",
                            self.card.subject()
                        );
                        super::answers::act(self.state, project, id, choice);
                        return;
                    }
                }
                super::policy::Raised::Forgotten => {}
            }
            let _ =
                self.state
                    .runtime
                    .store
                    .clear_raised_question(project.as_str(), &self.owner, id);
        }
        self.ask(files, agent);
    }

    /// Asks the question and remembers it on the `raised` row.
    fn ask(&self, files: &FileStore, agent: &str) {
        let project = &self.card.project;
        let name_of = |id: &str| {
            files
                .registered_agent(project, id)
                .ok()
                .flatten()
                .map_or_else(|| id.to_owned(), |agent| agent.name)
        };
        let lang = self.lang();
        let mut choices = vec![Choice {
            id: RESUME_SAME.to_owned(),
            label: resume_same_label(lang, &name_of(agent)),
        }];
        for other in files
            .execution_agents(project)
            .into_iter()
            .filter(|other| other.id != agent)
            .take(MAX_OTHERS)
        {
            choices.push(Choice {
                id: format!("{RESUME_PREFIX}{}", other.id),
                label: resume_other_label(lang, &other.name),
            });
        }
        choices.push(Choice {
            id: STOP.to_owned(),
            label: stop_label(lang).to_owned(),
        });
        let sleeping = crate::system::mode::current(
            &crate::system::mode::data_dir_of(&self.state.shared),
            project.as_str(),
        ) == ModeKind::Sleep;
        let input = AskInput {
            actor: crate::domain::Actor::Ai,
            held: sleeping,
            urgent: None,
            kind: QuestionKind::Decision,
            questions: vec![AskQuestion {
                body: self.question_body(&name_of(agent)),
                choices,
                recommended_choice_id: Some(RESUME_SAME.to_owned()),
                tasks: Vec::new(),
                images: Vec::new(),
            }],
            tasks: vec![self.card.task.id],
        };
        let Ok(asked) = files.ask_questions(project, input, crate::clock::now()) else {
            return;
        };
        if let Some(question) = asked.first() {
            self.record("raised", None);
            let _ = self.state.runtime.store.set_recovery_question(
                project.as_str(),
                &self.owner,
                &question.id,
            );
            refresh_index(self.state);
        }
    }

    /// What cannot move on, and why, in words that need no knowledge of the board's insides.
    fn question_body(&self, agent: &str) -> String {
        let task = &self.card.task;
        let unmet: Vec<(String, String)> = match &self.card.epic {
            Some(epic) => epic.unmet.clone(),
            None => task
                .acceptance
                .iter()
                .filter(|item| !item.done)
                .map(|item| (item.id.clone(), item.text.clone()))
                .collect(),
        };
        let who = match &self.card.epic {
            Some(epic) => Who::Epic(epic.id.as_str(), epic.name.trim()),
            None => Who::Card(task.id, task.title.trim()),
        };
        body(
            self.lang(),
            &who,
            &Why {
                reason: self.reason,
                agent,
                denied: self.card.info.detail.as_deref(),
                unmet: &unmet,
            },
        )
    }

    /// The language the board writes the question in: the board's saved language.
    fn lang(&self) -> Lang {
        crate::foundation::lang::saved_lang(&self.state.shared)
    }
}

/// What the question is about: an epic (id and name) or a card (number and title).
enum Who<'a> {
    Epic(&'a str, &'a str),
    Card(i64, &'a str),
}

/// Why the run cannot move on: the reason, the agent's name, the refused operation of a
/// denial, and the unmet conditions of a run that ended with them.
struct Why<'a> {
    reason: RunReason,
    agent: &'a str,
    denied: Option<&'a str>,
    unmet: &'a [(String, String)],
}

/// The text of the question in `lang`. Ids, names, titles, and conditions are kept as written.
fn body(lang: Lang, who: &Who<'_>, why: &Why<'_>) -> String {
    let text = match lang {
        Lang::En => {
            let who = match who {
                Who::Epic(id, name) => format!("Epic {id} ({name})"),
                Who::Card(id, title) => format!("Card #{id} ({title})"),
            };
            format!(
                "{who} cannot move on by itself: {}.\n\nHow should it continue?",
                why_en(why)
            )
        }
        Lang::Ja => {
            let who = match who {
                Who::Epic(id, name) => format!("エピック {id}（{name}）"),
                Who::Card(id, title) => format!("カード #{id}（{title}）"),
            };
            format!(
                "{who}は自力で先に進めません。{}\n\nどのように続けますか？",
                why_ja(why)
            )
        }
    };
    text.chars().take(4_900).collect()
}

fn unmet_list(unmet: &[(String, String)]) -> String {
    unmet
        .iter()
        .map(|(id, item)| format!("\n- {id}: {}", item.trim()))
        .collect()
}

fn why_en(why: &Why<'_>) -> String {
    let agent = why.agent;
    match why.reason {
        RunReason::Failed => {
            format!("the runs of {agent} kept failing, and trying again by itself did not help")
        }
        RunReason::Stalled => {
            format!("{agent} kept making no progress, and restarting it by itself did not help")
        }
        RunReason::Denied => {
            let denied = why.denied.unwrap_or("an operation");
            format!("{agent} was refused an operation it needs ({denied}), also after trying again")
        }
        RunReason::EndedUnmet => format!(
            "{agent} finished its work twice, but these acceptance conditions are still not met:\n{}",
            unmet_list(why.unmet)
        ),
        RunReason::AuthRequired => {
            format!("{agent} needs to be signed in, and no other agent can take the run over")
        }
        _ => format!("{agent} reached its usage limit, and no other agent can take the run over"),
    }
}

/// Each reason ends its own sentence, so a list of conditions is not followed by a stray period.
fn why_ja(why: &Why<'_>) -> String {
    let agent = why.agent;
    match why.reason {
        RunReason::Failed => {
            format!("{agent}の実行が失敗し続け、自動で再試行しても解決しませんでした。")
        }
        RunReason::Stalled => {
            format!("{agent}が進まない状態が続き、自動で再起動しても解決しませんでした。")
        }
        RunReason::Denied => match why.denied {
            Some(denied) => {
                format!("{agent}が必要な操作（{denied}）を拒否され、再試行しても通りませんでした。")
            }
            None => format!("{agent}が必要な操作を拒否され、再試行しても通りませんでした。"),
        },
        RunReason::EndedUnmet => format!(
            "{agent}は2回作業を終えましたが、次の完了条件がまだ満たされていません。\n{}",
            unmet_list(why.unmet)
        ),
        RunReason::AuthRequired => {
            format!("{agent}のサインインが必要で、ほかに実行を引き継げるエージェントがありません。")
        }
        _ => {
            format!("{agent}が使用量の上限に達し、ほかに実行を引き継げるエージェントがありません。")
        }
    }
}

/// The labels of the choices: resume with the same agent, resume with another, stop.
fn resume_same_label(lang: Lang, agent: &str) -> String {
    match lang {
        Lang::En => format!("Resume with {agent}"),
        Lang::Ja => format!("{agent}で再開する"),
    }
}

fn resume_other_label(lang: Lang, agent: &str) -> String {
    match lang {
        Lang::En => format!("Resume with {agent} instead"),
        Lang::Ja => format!("代わりに{agent}で再開する"),
    }
}

fn stop_label(lang: Lang) -> &'static str {
    lang.pick("Stop here", "ここで止める")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_ids_are_valid_and_tell_the_actions_apart() {
        let ids = [RESUME_SAME, "resume-A-12", STOP];
        for id in ids {
            assert!(
                id.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            );
        }
        assert_eq!("resume-A-12".strip_prefix(RESUME_PREFIX), Some("A-12"));
        assert_eq!(RESUME_SAME.strip_prefix(RESUME_PREFIX), Some("same"));
    }

    fn why<'a>(reason: RunReason, unmet: &'a [(String, String)]) -> Why<'a> {
        Why {
            reason,
            agent: "Codex",
            denied: Some("git push"),
            unmet,
        }
    }

    #[test]
    fn the_labels_follow_the_board_language() {
        assert_eq!(resume_same_label(Lang::En, "Codex"), "Resume with Codex");
        assert_eq!(
            resume_other_label(Lang::En, "Claude"),
            "Resume with Claude instead"
        );
        assert_eq!(stop_label(Lang::En), "Stop here");
        assert_eq!(resume_same_label(Lang::Ja, "Codex"), "Codexで再開する");
        assert_eq!(
            resume_other_label(Lang::Ja, "Claude"),
            "代わりにClaudeで再開する"
        );
        assert_eq!(stop_label(Lang::Ja), "ここで止める");
    }

    #[test]
    fn the_english_body_is_unchanged() {
        let card = Who::Card(12, "Sort the list");
        assert_eq!(
            body(Lang::En, &card, &why(RunReason::RateLimited, &[])),
            "Card #12 (Sort the list) cannot move on by itself: Codex reached its usage limit, and no other agent can take the run over.\n\nHow should it continue?"
        );
        let unmet = [("AC-1".to_owned(), " Sorted ".to_owned())];
        let epic = Who::Epic("SORT", "Sorting");
        assert_eq!(
            body(Lang::En, &epic, &why(RunReason::EndedUnmet, &unmet)),
            "Epic SORT (Sorting) cannot move on by itself: Codex finished its work twice, but these acceptance conditions are still not met:\n\n- AC-1: Sorted.\n\nHow should it continue?"
        );
    }

    #[test]
    fn every_reason_has_a_japanese_body() {
        let unmet = [("AC-1".to_owned(), "並べ替える".to_owned())];
        let card = Who::Card(12, "一覧を並べ替える");
        let cases = [
            (RunReason::Failed, "Codexの実行が失敗し続け"),
            (RunReason::Stalled, "Codexが進まない状態が続き"),
            (RunReason::Denied, "Codexが必要な操作（git push）を拒否され"),
            (
                RunReason::EndedUnmet,
                "次の完了条件がまだ満たされていません。\n\n- AC-1: 並べ替える",
            ),
            (RunReason::AuthRequired, "Codexのサインインが必要で"),
            (RunReason::RateLimited, "Codexが使用量の上限に達し"),
        ];
        for (reason, part) in cases {
            let text = body(Lang::Ja, &card, &why(reason, &unmet));
            assert!(
                text.starts_with("カード #12（一覧を並べ替える）は自力で先に進めません。"),
                "{text}"
            );
            assert!(text.contains(part), "{text}");
            assert!(text.ends_with("\n\nどのように続けますか？"), "{text}");
        }
        let epic = Who::Epic("SORT", "並べ替え");
        let text = body(Lang::Ja, &epic, &why(RunReason::Failed, &[]));
        assert!(text.starts_with("エピック SORT（並べ替え）は"));
    }
}
