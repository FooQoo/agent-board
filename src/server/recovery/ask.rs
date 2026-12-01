//! The question the board raises when automatic recovery gives up: a run that kept failing,
//! stalling, being denied an operation, or ending with its conditions unmet, or a usage limit or
//! a missing sign-in that no other agent can take over. It is asked in the person's terms (what
//! cannot move on and why), with the actions that follow from the answer: resume with the same
//! agent, resume with another agent, or stop. It is a decision like any other, so it notifies and
//! is held while sleep mode is on, and the card waits on it until it is answered.

use super::step::Step;
use crate::domain::RunReason;
use crate::file_store::model::Choice;
use crate::file_store::qa::QuestionKind;
use crate::file_store::{AskInput, AskQuestion, FileStore};
use crate::mode::ModeKind;
use crate::server::store::refresh_index;

/// The choice that resumes the run with the agent that ran it.
pub(super) const RESUME_SAME: &str = "resume-same";
/// The prefix of the choices that resume the run with another agent: `resume-A-2`.
pub(super) const RESUME_PREFIX: &str = "resume-";
/// The choice that leaves the run stopped.
pub(super) const STOP: &str = "stop";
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
            // A question that is still open stands; one that was answered or withdrawn is
            // forgotten, so this stop raises a new one.
            if super::question_open(files, project, &raised.question_id) {
                return;
            }
            let _ = self
                .state
                .runtime
                .store
                .clear_raised(project.as_str(), &self.owner);
        }
        let name_of = |id: &str| {
            files
                .registered_agent(project, id)
                .ok()
                .flatten()
                .map_or_else(|| id.to_owned(), |agent| agent.name)
        };
        let mut choices = vec![Choice {
            id: RESUME_SAME.to_owned(),
            label: format!("Resume with {}", name_of(agent)),
        }];
        for other in files
            .execution_agents(project)
            .into_iter()
            .filter(|other| other.id != agent)
            .take(MAX_OTHERS)
        {
            choices.push(Choice {
                id: format!("{RESUME_PREFIX}{}", other.id),
                label: format!("Resume with {} instead", other.name),
            });
        }
        choices.push(Choice {
            id: STOP.to_owned(),
            label: "Stop here".to_owned(),
        });
        let sleeping = crate::mode::current(
            &crate::mode::data_dir_of(&self.state.shared),
            project.as_str(),
        ) == ModeKind::Sleep;
        let input = AskInput {
            actor: crate::domain::Actor::Ai,
            brainstorm: None,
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
        let why = match self.reason {
            RunReason::Failed => {
                format!("the runs of {agent} kept failing, and trying again by itself did not help")
            }
            RunReason::Stalled => {
                format!("{agent} kept making no progress, and restarting it by itself did not help")
            }
            RunReason::Denied => {
                let denied = self.card.info.detail.as_deref().unwrap_or("an operation");
                format!(
                    "{agent} was refused an operation it needs ({denied}), also after trying again"
                )
            }
            RunReason::EndedUnmet => {
                let mut text = format!(
                    "{agent} finished its work twice, but these acceptance conditions are still not met:\n"
                );
                for (id, item) in &unmet {
                    text.push_str(&format!("\n- {id}: {}", item.trim()));
                }
                text
            }
            RunReason::AuthRequired => {
                format!("{agent} needs to be signed in, and no other agent can take the run over")
            }
            _ => {
                format!("{agent} reached its usage limit, and no other agent can take the run over")
            }
        };
        let who = match &self.card.epic {
            Some(epic) => format!("Epic {} ({})", epic.id.as_str(), epic.name.trim()),
            None => format!("Card #{} ({})", task.id, task.title.trim()),
        };
        format!("{who} cannot move on by itself: {why}.\n\nHow should it continue?")
            .chars()
            .take(4_900)
            .collect()
    }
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
}
