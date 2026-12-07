//! Returning the outcome of work done off the board to an existing card: one result that says
//! what was changed, what was checked, and where the work is (`agboard result return`).
//!
//! The return is recorded as an ordinary result, with the same history line and the same retry
//! key. It is a report that changes nothing else (a progress result bound to no plan) unless the
//! caller asks to finish and the card is ready for its final result: every acceptance condition
//! met, every other planned result delivered, no final result yet, no run in progress and no
//! question waiting. Only then is it the final result, handed to the ordinary final-result path,
//! and the card goes through the ordinary automatic Done. Every check is made again under the
//! project lock, against the files as they are.
//!
//! A retry with the same key finds the result that exists and returns it as it was recorded,
//! whatever the card's state is now, so a lost answer can be asked again, even after the card is
//! Done. The same key with a different content is refused.

use super::result_return_grant::{ReturnGrant, check_grant, clean};
use super::result_return_rules::{ReportOnly, report_only_reasons};
use chrono::{DateTime, Utc};

use super::result::ResultInput;
use super::result_record::Source;
use super::result_text::{clean_text, invalid};
use crate::business::decisions::record::QaIndex;
use crate::business::store::model::TaskView;
use crate::business::store::ops::{PutRunState, lock_project};
use crate::business::store::{FileStore, reader};
use crate::domain::{Column, ProjectId, ResultKind, TaskResult};
use crate::error::CliError;

/// What the caller returns to the card.
#[derive(Debug, Clone)]
pub struct ReturnInput {
    /// What was changed.
    pub summary: String,
    /// What was actually checked; without it the return is a report only.
    pub checked: Option<String>,
    /// The pull request or another place where the work is.
    pub link: Option<String>,
    /// An explicit key for retries; `None` derives it from the content.
    pub key: Option<String>,
    /// The caller says the work is finished and asks for the final result.
    pub finish: bool,
}

/// The outcome of a return.
#[derive(Debug, Clone)]
pub struct ReturnedResult {
    pub result: TaskResult,
    /// `false` when the key already existed and nothing was written.
    pub created: bool,
    /// Why the result is a report only; empty for a final result and for a retry.
    pub report_only: Vec<ReportOnly>,
    /// Whether the card is Done, as read again after the return.
    pub done: bool,
    pub task: TaskView,
}

/// What the return saved, or found saved, before the card is read again.
struct Receipt {
    result: TaskResult,
    created: bool,
    report_only: Vec<ReportOnly>,
}

impl FileStore {
    /// Return the outcome of work done off the board to card `id` of `project`. A card that is
    /// Done, a draft, or archived takes no new return; a retry of one already recorded is
    /// answered with the recorded result. `put_run_state` puts the run state the board shows on
    /// the card, so a card the board runs counts as running.
    ///
    /// `grant` is a person's approval of this one report, for a card the calling session may
    /// not write. It is checked here, under the lock, and lets this write and the automatic Done
    /// that follows it through the write guard; a report approved as a report never becomes the
    /// final result.
    pub fn return_result(
        &self,
        project: &ProjectId,
        id: i64,
        input: ReturnInput,
        grant: Option<&ReturnGrant>,
        put_run_state: PutRunState<'_>,
        now: DateTime<Utc>,
    ) -> Result<ReturnedResult, CliError> {
        let shared = self.shared_dir();
        let (project_dir, lock) = lock_project(shared, project)?;
        let task = reader::read_task_strict(shared, project, id)?;

        let cleaned = clean(&input)?;
        let key = cleaned.key.clone();
        let link = cleaned.link.clone();
        let text = self.return_text(project, &task, &cleaned)?;

        if let Some(existing) = task.results.iter().find(|r| r.key == key) {
            if existing.summary != text || existing.link != link {
                return Err(invalid("key", "This key was used for a different result."));
            }
            let result = existing.clone();
            // Asking for the receipt needs no write permission; completing the card does, as for
            // the first send, so a session that may not write the card only reads the answer.
            let may_complete = crate::business::store::ops::assignment::ensure_session_may_write(
                shared,
                &project_dir,
                &task,
            )
            .is_ok();
            drop(lock);
            let receipt = Receipt {
                result,
                created: false,
                report_only: Vec::new(),
            };
            return self.answer(project, id, receipt, may_complete, now);
        }

        if task.archived_at.is_some() {
            return Err(CliError::TaskArchived { id });
        }
        if task.draft.is_some() {
            return Err(CliError::TaskIsDraft { id });
        }
        if task.task_status == Column::Done {
            return Err(CliError::TaskIsDone { id });
        }

        let mut view = reader::read_task_locked(shared, project, id)?;
        put_run_state(shared, project, std::slice::from_mut(&mut view));
        let index = QaIndex::load(shared, &project_dir)?;
        let mut report_only = report_only_reasons(&view, &index, &input, cleaned.checked.is_some());
        let approved_final = grant
            .map(|grant| check_grant(&index, grant, id, &cleaned, input.finish, now))
            .transpose()?;
        if approved_final == Some(false) && report_only.is_empty() {
            report_only.push(ReportOnly::ApprovedAsReport);
        }
        // The approval lets this one write, and the automatic Done of this card, through the
        // write guard; it is dropped before anything else runs.
        let _exempt = approved_final
            .is_some()
            .then(crate::business::store::ops::assignment::exempt);
        let kind = if report_only.is_empty() {
            ResultKind::Final
        } else {
            ResultKind::Progress
        };
        let recorded = self.add_result_locked(
            project,
            &project_dir,
            id,
            ResultInput {
                kind,
                title: None,
                summary: text,
                link,
                images: Vec::new(),
                key: Some(key),
                published: None,
                plan: None,
            },
            now,
            Source::Agent,
        )?;
        drop(lock);
        let receipt = Receipt {
            result: recorded.result,
            created: recorded.created,
            report_only,
        };
        self.answer(project, id, receipt, true, now)
    }

    /// The text of the result: the summary, and what was checked under its label in the
    /// language of the card's history.
    pub(super) fn return_text(
        &self,
        project: &ProjectId,
        task: &crate::business::store::model::TaskFile,
        cleaned: &super::result_return_grant::Cleaned,
    ) -> Result<String, CliError> {
        let language = self.history_language(project, task)?;
        let text = match &cleaned.checked {
            Some(checked) => format!(
                "{}\n\n{} {checked}",
                cleaned.summary,
                language.text("Checked:", "確認したこと:")
            ),
            None => cleaned.summary.clone(),
        };
        clean_text("summary", &text)
    }

    /// Run the automatic Done of the card after a final result, when the session may write the
    /// card, then read it again.
    fn answer(
        &self,
        project: &ProjectId,
        id: i64,
        receipt: Receipt,
        may_complete: bool,
        now: DateTime<Utc>,
    ) -> Result<ReturnedResult, CliError> {
        let Receipt {
            result,
            created,
            report_only,
        } = receipt;
        if result.kind == ResultKind::Final && may_complete {
            // The result is saved whatever happens here: a card that cannot be completed now is
            // left to the serve, and the answer says it is not Done.
            let _ = self.auto_complete_task(project, id, now);
        }
        let task = reader::read_task(self.shared_dir(), project, id)?;
        Ok(ReturnedResult {
            done: task.task_status == Column::Done,
            result,
            created,
            report_only,
            task,
        })
    }
}
