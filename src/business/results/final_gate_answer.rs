//! What the person's answer to a held final result's question does. The board acts in the same
//! call that saves the answer, under the project lock, without waiting for the agent.
//!
//! - `remove`: the unmet conditions leave the card's acceptance list, the held result is
//!   recorded as the agent would have recorded it, and the watcher then completes the card.
//! - `continue` (and a note without a choice): the held result is discarded.
//! - `stop`: the held result is discarded; the server stops the card's run.

use std::path::Path;

use chrono::{DateTime, Utc};

use super::final_gate::{REMOVE, STOP, unmet_conditions};
use super::result::ResultInput;
use super::result_record::Source;
use crate::business::decisions::AnswerItem;
use crate::business::decisions::record::{QaIndex, Question};
use crate::business::store::FileStore;
use crate::business::store::model::{HeldFinal, HistoryRecord, TaskFile};
use crate::business::store::ops::assignment;
use crate::business::store::ops::{save_task, save_task_with_markdown, write_parts};
use crate::business::store::{TaskTextParts, reader};
use crate::domain::{ProjectId, ResultKind};
use crate::error::CliError;

/// What the person chose for a held final result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    Remove,
    Continue,
    Stop,
}

impl Choice {
    /// A note without one of the three choices keeps the agent working.
    fn of(question: &Question) -> Choice {
        match question.reply.as_ref().and_then(|r| r.choice.as_deref()) {
            Some(REMOVE) => Choice::Remove,
            Some(STOP) => Choice::Stop,
            _ => Choice::Continue,
        }
    }
}

fn ids_text(ids: &[String]) -> String {
    ids.join(", ")
}

impl FileStore {
    /// The cards whose held final result the answers `items` would stop: the question of the
    /// held record is answered with `stop`. Read before the answers are saved, so the server
    /// can stop their runs afterwards. Cards that cannot be read are left out.
    pub fn held_final_stops(&self, project: &ProjectId, items: &[AnswerItem]) -> Vec<i64> {
        let shared = self.shared_dir();
        let Ok(project_dir) = reader::project_dir_checked(shared, project) else {
            return Vec::new();
        };
        let Ok(index) = QaIndex::load(shared, &project_dir) else {
            return Vec::new();
        };
        let mut cards = Vec::new();
        for item in items
            .iter()
            .filter(|i| i.choice_id.as_deref() == Some(STOP))
        {
            let Some(question) = index.question(&item.question_id) else {
                continue;
            };
            for id in &question.tasks {
                let holds = reader::read_task_strict(shared, project, *id)
                    .ok()
                    .and_then(|task| task.held_final)
                    .is_some_and(|held| {
                        held.question_id.as_deref() == Some(item.question_id.as_str())
                    });
                if holds && !cards.contains(id) {
                    cards.push(*id);
                }
            }
        }
        cards
    }

    /// Act on the answers just saved: for each answered question that is some card's held
    /// final-result question, do what the choice says. The caller holds the project lock.
    pub(in crate::business) fn apply_gate_answers(
        &self,
        project: &ProjectId,
        project_dir: &Path,
        planned: &[(Question, Question)],
        at: DateTime<Utc>,
    ) -> Result<(), CliError> {
        let shared = self.shared_dir();
        for (_, next) in planned {
            let choice = Choice::of(next);
            for id in &next.tasks {
                let Ok(task) = reader::read_task_strict(shared, project, *id) else {
                    continue;
                };
                let Some(held) = task.held_final.clone() else {
                    continue;
                };
                if held.question_id.as_deref() == Some(next.id.as_str()) {
                    self.apply_choice(project, project_dir, task, held, choice, at)?;
                }
            }
        }
        Ok(())
    }

    fn apply_choice(
        &self,
        project: &ProjectId,
        project_dir: &Path,
        mut task: TaskFile,
        held: HeldFinal,
        choice: Choice,
        at: DateTime<Utc>,
    ) -> Result<(), CliError> {
        let shared = self.shared_dir();
        let _exempt = assignment::exempt();
        let language = self.history_language(project, &task)?;
        let unmet = unmet_conditions(shared, project_dir, task.id)?;
        let ids: Vec<String> = unmet.iter().map(|item| item.id.clone()).collect();
        let (english, japanese) = match choice {
            Choice::Remove => (
                format!(
                    "The person removed the unmet conditions ({}) to complete the card.",
                    ids_text(&ids)
                ),
                format!(
                    "ユーザーが未達成の条件（{}）を外して、カードを完了させることにしました。",
                    ids_text(&ids)
                ),
            ),
            Choice::Continue => (
                format!(
                    "The person asked the agent to keep working on the unmet conditions ({}); the held final result was discarded.",
                    ids_text(&held.unmet)
                ),
                format!(
                    "ユーザーが未達成の条件（{}）の作業を続けるよう依頼しました。保留中の最終成果は破棄しました。",
                    ids_text(&held.unmet)
                ),
            ),
            Choice::Stop => (
                "The person stopped the run; the held final result was discarded.".to_owned(),
                "ユーザーが実行を止めました。保留中の最終成果は破棄しました。".to_owned(),
            ),
        };
        task.held_final = None;
        task.history.push(HistoryRecord {
            at,
            reason: language.text(&english, &japanese).to_owned(),
            by: crate::business::store::writer::by(),
        });
        task.updated_at = at;
        if choice != Choice::Remove {
            return save_task(shared, project_dir, &task);
        }

        // Only the unmet conditions leave the list; the others keep their IDs and states.
        let md_path = crate::business::store::layout::task_md(
            &crate::business::store::layout::task_dir(project_dir, task.id),
        );
        let label = crate::business::store::layout::shared_label(shared, &md_path);
        let text = crate::business::store::io::read_text(&md_path, &label)?;
        let mut items = crate::business::store::history::parse_task(
            &text,
            crate::business::store::history::ParseMode::Stored,
        )
        .acceptance;
        items.retain(|item| !ids.contains(&item.id));
        let markdown = write_parts(
            shared,
            project_dir,
            &mut task,
            TaskTextParts {
                acceptance: Some(&items),
                ..Default::default()
            },
        )?;
        save_task_with_markdown(shared, project_dir, &task, markdown.as_deref())?;
        let input = ResultInput {
            kind: ResultKind::Final,
            title: Some(held.title),
            summary: held.summary,
            link: held.link,
            images: Vec::new(),
            key: Some(held.key),
            published: None,
            plan: held.plan,
        };
        self.add_result_locked(
            project,
            project_dir,
            task.id,
            input,
            at,
            Source::Held(&held.attachment_ids),
        )?;
        Ok(())
    }
}
