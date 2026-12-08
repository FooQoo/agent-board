//! The final-result gate: an AI card with unmet acceptance conditions does not take a final
//! result. The result is held in `task.json` (`heldFinal`), a question with three choices is
//! filed for the person, and the agent gets `final_result_held`. The person's answer decides
//! what happens (`final_gate_answer`).
//!
//! Only an AI card in Todo or Doing is gated. A Done card taking its first late final result,
//! a publication record, and a progress result are not.

use std::path::Path;

use chrono::{DateTime, Utc};

use super::result_record::{remove_files, store_images};
use crate::business::decisions::record::{MessageState, QaIndex};
use crate::business::decisions::{AskInput, AskQuestion};
use crate::business::store::FileStore;
use crate::business::store::frontmatter::AcceptanceItem;
use crate::business::store::history::{ParseMode, parse_task};
use crate::business::store::model::{Choice, HeldFinal, TaskFile};
use crate::business::store::ops::{lock_project, save_task};
use crate::business::store::{io, layout, reader};
use crate::domain::{Actor, Assignee, AttachmentInput, Column, ProjectId};
use crate::error::CliError;
use crate::foundation::lang::Lang;
use crate::foundation::lang::saved_lang;

/// The choice that removes the unmet conditions and completes the card.
pub(super) const REMOVE: &str = "remove";
/// The choice that lets the agent keep working.
const CONTINUE: &str = "continue";
/// The choice that stops the run.
pub(super) const STOP: &str = "stop";

/// Whether the choice IDs of a question are the three the board offers for a held final result.
/// The held record is cleared when the answer is saved, so the question is known by its choices.
pub fn is_gate_choices(ids: &[&str]) -> bool {
    ids == [REMOVE, CONTINUE, STOP]
}

/// The cleaned fields of the result that would have been saved.
pub(super) struct Candidate<'a> {
    pub title: &'a str,
    pub summary: &'a str,
    pub link: Option<&'a str>,
    pub key: &'a str,
    pub plan: Option<&'a str>,
}

/// The acceptance conditions of the card that are not met, from its TASK.md. A TASK.md whose
/// conditions cannot be read has none to list.
pub(super) fn unmet_conditions(
    shared: &Path,
    project_dir: &Path,
    id: i64,
) -> Result<Vec<AcceptanceItem>, CliError> {
    let md_path = layout::task_md(&layout::task_dir(project_dir, id));
    let label = layout::shared_label(shared, &md_path);
    let parsed = parse_task(&io::read_text(&md_path, &label)?, ParseMode::Stored);
    if !parsed.acceptance_defects.is_empty() {
        return Ok(Vec::new());
    }
    Ok(parsed.acceptance.into_iter().filter(|i| !i.done).collect())
}

fn question_is_open(shared: &Path, project_dir: &Path, question: &str) -> Result<bool, CliError> {
    let index = QaIndex::load(shared, project_dir)?;
    Ok(index
        .question(question)
        .is_some_and(|q| matches!(q.state(), MessageState::Open | MessageState::Held)))
}

/// The error of a held result. An empty `question_id` asks the caller to file the question
/// once it has released the lock.
fn held(id: i64, question_id: &str, unmet: Vec<String>) -> CliError {
    CliError::FinalResultHeld {
        id,
        question_id: question_id.to_owned(),
        unmet,
    }
}

/// Hold the final result when the card has unmet conditions, as `FinalResultHeld`; otherwise
/// drop a held record that no longer applies and let the caller record the result.
///
/// An open question of an earlier held attempt is answered with the same error and no new
/// question. The images of the delivery are stored as ordinary attachments at once; they stay
/// attached whatever the person answers.
pub(super) fn hold_if_unmet(
    shared: &Path,
    project_dir: &Path,
    task: &mut TaskFile,
    candidate: Candidate<'_>,
    images: &[AttachmentInput],
    at: DateTime<Utc>,
) -> Result<(), CliError> {
    if task.assignee != Assignee::Ai || !matches!(task.task_status, Column::Todo | Column::Doing) {
        return Ok(());
    }
    let unmet: Vec<String> = unmet_conditions(shared, project_dir, task.id)?
        .into_iter()
        .map(|item| item.id)
        .collect();
    if unmet.is_empty() {
        task.held_final = None;
        return Ok(());
    }
    if let Some(earlier) = &task.held_final {
        match &earlier.question_id {
            None => return Err(held(task.id, "", earlier.unmet.clone())),
            Some(question) if question_is_open(shared, project_dir, question)? => {
                return Err(held(task.id, question, earlier.unmet.clone()));
            }
            Some(_) => {}
        }
    }
    let (attachments, written) = store_images(shared, project_dir, task, images, at)?;
    task.held_final = Some(HeldFinal {
        question_id: None,
        title: candidate.title.to_owned(),
        summary: candidate.summary.to_owned(),
        link: candidate.link.map(str::to_owned),
        key: candidate.key.to_owned(),
        plan: candidate.plan.map(str::to_owned),
        attachment_ids: attachments.iter().map(|a| a.id.clone()).collect(),
        unmet: unmet.clone(),
        at,
    });
    task.updated_at = at;
    if let Err(error) = save_task(shared, project_dir, task) {
        remove_files(written);
        return Err(error);
    }
    Err(held(task.id, "", unmet))
}

/// The open question of a held final result whose conditions are all met now, so the agent's
/// new attempt makes it moot. The caller holds the project lock.
pub(super) fn stale_question(
    shared: &Path,
    project: &ProjectId,
    project_dir: &Path,
    id: i64,
) -> Option<String> {
    let task = reader::read_task_strict(shared, project, id).ok()?;
    let question = task.held_final?.question_id?;
    let open = question_is_open(shared, project_dir, &question).ok()?;
    let met = unmet_conditions(shared, project_dir, id).ok()?.is_empty();
    (open && met).then_some(question)
}

/// The three choices of the question, in the order they are shown, labeled in the board's
/// language. The ids are the same in every language.
fn choices(lang: Lang) -> Vec<Choice> {
    [
        (
            REMOVE,
            lang.pick(
                "Remove the unmet conditions and complete the card",
                "未達の条件を外してカードを完了する",
            ),
        ),
        (
            CONTINUE,
            lang.pick(
                "Let the agent keep working",
                "エージェントに作業を続けさせる",
            ),
        ),
        (STOP, lang.pick("Stop the run", "実行を止める")),
    ]
    .into_iter()
    .map(|(id, label)| Choice {
        id: id.to_owned(),
        label: label.to_owned(),
    })
    .collect()
}

fn question_body(lang: Lang, unmet: &[AcceptanceItem], ids: &[String]) -> String {
    let mut body = String::from(lang.pick(
        "The agent tried to finish this card with a final result, but some acceptance conditions are not met. The final result is held and is not recorded yet.\n\nUnmet conditions:\n\n",
        "エージェントが最終成果を出してこのカードを終えようとしましたが、満たされていない完了条件があります。最終成果は保留され、まだ記録されていません。\n\n未達の条件:\n\n",
    ));
    if unmet.is_empty() {
        for id in ids {
            body.push_str(&format!("- {id}\n"));
        }
    }
    for item in unmet {
        body.push_str(&format!("- {}: {}\n", item.id, item.text));
    }
    body.push_str(lang.pick("\nWhat should happen next?", "\nこの後どうしますか？"));
    body.chars().take(4_900).collect()
}

impl FileStore {
    /// File the question of a held final result and return `FinalResultHeld` naming it; any
    /// other error is returned as it is. Called after the project lock was released.
    pub(super) fn held_after_filing(
        &self,
        project: &ProjectId,
        id: i64,
        now: DateTime<Utc>,
    ) -> CliError {
        self.file_gate_question(project, id, now)
            .unwrap_or_else(|error| error)
    }

    fn file_gate_question(
        &self,
        project: &ProjectId,
        id: i64,
        now: DateTime<Utc>,
    ) -> Result<CliError, CliError> {
        let shared = self.shared_dir();
        let (project_dir, lock) = lock_project(shared, project)?;
        let task = reader::read_task_strict(shared, project, id)?;
        let Some(earlier) = task.held_final else {
            return Err(CliError::TaskNotFound { id });
        };
        if let Some(question) = &earlier.question_id {
            return Ok(held(id, question, earlier.unmet));
        }
        let unmet = unmet_conditions(shared, &project_dir, id)?;
        drop(lock);
        let lang = saved_lang(shared);
        let filed = self.ask_questions(
            project,
            AskInput {
                actor: Actor::Ai,
                held: false,
                kind: crate::business::decisions::record::QuestionKind::Decision,
                urgent: None,
                questions: vec![AskQuestion {
                    body: question_body(lang, &unmet, &earlier.unmet),
                    choices: choices(lang),
                    recommended_choice_id: None,
                    tasks: Vec::new(),
                    images: Vec::new(),
                }],
                tasks: vec![id],
            },
            now,
        )?;
        let question = filed.first().map(|q| q.id.clone()).unwrap_or_default();
        self.link_gate_question(project, id, &question, earlier.unmet, now)
    }

    /// Link the question just filed for the held final result of card `id`, which was filed
    /// outside the lock. When a concurrent attempt linked its own question first, or the held
    /// result went meanwhile, the question just filed is moot and is withdrawn, so the card
    /// does not wait for an answer that changes nothing. With no held result left, the agent is
    /// still told the question it filed: its wait ends as withdrawn, and the agent reads the card
    /// again before it records the result again.
    fn link_gate_question(
        &self,
        project: &ProjectId,
        id: i64,
        question: &str,
        unmet: Vec<String>,
        now: DateTime<Utc>,
    ) -> Result<CliError, CliError> {
        let shared = self.shared_dir();
        let (project_dir, lock) = lock_project(shared, project)?;
        let mut task = reader::read_task_strict(shared, project, id)?;
        let linked = match task.held_final.as_mut() {
            Some(current) if current.question_id.is_none() => {
                current.question_id = Some(question.to_owned());
                save_task(shared, &project_dir, &task)?;
                Ok(question.to_owned())
            }
            Some(current) => Err(current.question_id.clone()),
            None => Err(None),
        };
        drop(lock);
        match linked {
            Ok(question) => Ok(held(id, &question, unmet)),
            Err(other) => {
                if let Err(error) = self.withdraw_message(project, question, Actor::Ai, now) {
                    eprintln!("final result gate: {question} of card #{id} stays open: {error}");
                }
                Ok(held(id, other.as_deref().unwrap_or(question), unmet))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, text: &str) -> AcceptanceItem {
        AcceptanceItem {
            id: id.to_owned(),
            text: text.to_owned(),
            done: false,
        }
    }

    #[test]
    fn the_choices_keep_their_ids_and_take_the_board_language() {
        let en = choices(Lang::En);
        let ja = choices(Lang::Ja);
        let ids = |c: &[Choice]| c.iter().map(|c| c.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&en), [REMOVE, CONTINUE, STOP]);
        assert_eq!(ids(&ja), ids(&en));
        let labels = |c: &[Choice]| c.iter().map(|c| c.label.clone()).collect::<Vec<_>>();
        assert_eq!(
            labels(&en),
            [
                "Remove the unmet conditions and complete the card",
                "Let the agent keep working",
                "Stop the run",
            ]
        );
        assert_eq!(
            labels(&ja),
            [
                "未達の条件を外してカードを完了する",
                "エージェントに作業を続けさせる",
                "実行を止める",
            ]
        );
    }

    #[test]
    fn the_body_lists_the_unmet_conditions_in_the_board_language() {
        let unmet = [item("AC-2", "The list is sorted.")];
        let en = question_body(Lang::En, &unmet, &[]);
        assert!(en.starts_with("The agent tried to finish this card"));
        assert!(en.contains("- AC-2: The list is sorted.\n"));
        assert!(en.ends_with("What should happen next?"));
        let ja = question_body(Lang::Ja, &unmet, &[]);
        assert!(ja.starts_with("エージェントが最終成果を出して"));
        assert!(ja.contains("未達の条件:\n\n- AC-2: The list is sorted.\n"));
        assert!(ja.ends_with("この後どうしますか？"));
        let ids = question_body(Lang::Ja, &[], &["AC-1".to_owned()]);
        assert!(ids.contains("- AC-1\n"));
    }
}

#[cfg(test)]
mod link_tests {
    use super::*;
    use crate::business::decisions::record::QuestionStatus;
    use crate::business::results::ResultInput;
    use crate::domain::{Assignee, NewTask, ResultKind};

    #[test]
    fn a_question_filed_after_the_held_result_went_is_withdrawn() {
        let root = tempfile::tempdir().unwrap();
        let store = FileStore::open(&root.path().join("shared"));
        let now = crate::clock::now();
        let project = store.create_project("Gate", now).unwrap().id;
        let id = store
            .create_task(
                &project,
                NewTask {
                    title: "Card".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: First\n    done: false\n---\n\nBody\n".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                now,
            )
            .unwrap()
            .id;
        let held = store.add_result(
            &project,
            id,
            ResultInput {
                kind: ResultKind::Final,
                title: None,
                summary: "All done.".into(),
                link: None,
                images: Vec::new(),
                key: None,
                published: None,
                plan: None,
            },
            now,
        );
        assert!(
            matches!(held, Err(CliError::FinalResultHeld { .. })),
            "{held:?}"
        );
        // A concurrent attempt filed its question while the held result went meanwhile.
        let filed = store
            .ask_questions(
                &project,
                AskInput {
                    actor: Actor::Ai,
                    held: false,
                    kind: crate::business::decisions::record::QuestionKind::Decision,
                    urgent: None,
                    questions: vec![AskQuestion {
                        body: "Late question".into(),
                        choices: choices(Lang::En),
                        recommended_choice_id: None,
                        tasks: Vec::new(),
                        images: Vec::new(),
                    }],
                    tasks: vec![id],
                },
                now,
            )
            .unwrap();
        let late = filed[0].id.clone();
        {
            let shared = store.shared_dir();
            let (project_dir, _lock) = lock_project(shared, &project).unwrap();
            let mut task = reader::read_task_strict(shared, &project, id).unwrap();
            task.held_final = None;
            save_task(shared, &project_dir, &task).unwrap();
        }

        let linked = store
            .link_gate_question(&project, id, &late, Vec::new(), now)
            .unwrap();
        assert!(
            matches!(&linked, CliError::FinalResultHeld { question_id, .. } if *question_id == late),
            "{linked:?}"
        );
        let question = store.question(&project, &late).unwrap();
        assert_eq!(question.status, QuestionStatus::Withdrawn);
    }
}
