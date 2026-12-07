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

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};

use super::result::ResultInput;
use super::result_record::Source;
use super::result_text::{clean_key, clean_link, clean_text, invalid};
use crate::business::decisions::record::QaIndex;
use crate::business::store::model::TaskView;
use crate::business::store::ops::{PutRunState, lock_project};
use crate::business::store::{FileStore, reader};
use crate::domain::{Assignee, Column, ProjectId, ResultKind, RunState, TaskResult};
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

/// Why a return is recorded as a report only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportOnly {
    /// The caller did not ask to finish.
    NotRequested,
    /// Nothing says what was checked.
    NoEvidence,
    /// The card is not an AI card in Todo or Doing, or its file was edited and waits for review:
    /// the board does not complete it.
    NotCompletable,
    /// A run of the card is in progress.
    Running,
    /// The card waits for an answer.
    Waiting,
    /// An acceptance condition is unmet or cannot be read.
    AcceptanceUnmet,
    /// Another planned result is not delivered, or the plans cannot be read.
    PlansPending,
    /// The card already has its final result.
    FinalRecorded,
}

impl ReportOnly {
    pub fn code(self) -> &'static str {
        match self {
            ReportOnly::NotRequested => "not_requested",
            ReportOnly::NoEvidence => "no_evidence",
            ReportOnly::NotCompletable => "not_completable",
            ReportOnly::Running => "running",
            ReportOnly::Waiting => "waiting",
            ReportOnly::AcceptanceUnmet => "acceptance_unmet",
            ReportOnly::PlansPending => "plans_pending",
            ReportOnly::FinalRecorded => "final_recorded",
        }
    }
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
    pub fn return_result(
        &self,
        project: &ProjectId,
        id: i64,
        input: ReturnInput,
        put_run_state: PutRunState<'_>,
        now: DateTime<Utc>,
    ) -> Result<ReturnedResult, CliError> {
        let shared = self.shared_dir();
        let (project_dir, lock) = lock_project(shared, project)?;
        let task = reader::read_task_strict(shared, project, id)?;

        let summary = clean_text("summary", &input.summary)?;
        let checked = input
            .checked
            .as_deref()
            .map(|text| clean_text("checked", text))
            .transpose()?;
        let link = input.link.as_deref().map(clean_link).transpose()?;
        let key = match input.key.as_deref() {
            Some(key) => clean_key(key)?,
            None => return_key(&summary, checked.as_deref(), link.as_deref(), input.finish),
        };
        let language = self.history_language(project, &task)?;
        let text = match &checked {
            Some(checked) => format!(
                "{summary}\n\n{} {checked}",
                language.text("Checked:", "確認したこと:")
            ),
            None => summary,
        };
        clean_text("summary", &text)?;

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
        let report_only = report_only_reasons(&view, &index, &input, checked.is_some());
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

/// Why the return cannot be the final result, in a fixed order; empty when it can.
fn report_only_reasons(
    view: &TaskView,
    index: &QaIndex,
    input: &ReturnInput,
    has_evidence: bool,
) -> Vec<ReportOnly> {
    let mut reasons = Vec::new();
    if !input.finish {
        reasons.push(ReportOnly::NotRequested);
    }
    if !has_evidence {
        reasons.push(ReportOnly::NoEvidence);
    }
    if view.assignee != Assignee::Ai
        || !matches!(view.task_status, Column::Todo | Column::Doing)
        || view.external_edit
    {
        reasons.push(ReportOnly::NotCompletable);
    }
    match view.effective_state() {
        RunState::Running => reasons.push(ReportOnly::Running),
        RunState::Paused => reasons.push(ReportOnly::Waiting),
        RunState::Idle => {}
    }
    if index.is_waiting(&view.question_ids, view.questions_error)
        && !reasons.contains(&ReportOnly::Waiting)
    {
        reasons.push(ReportOnly::Waiting);
    }
    if view.acceptance_error || view.acceptance.iter().any(|item| !item.done) {
        reasons.push(ReportOnly::AcceptanceUnmet);
    }
    let delivered = |plan: &str| {
        view.results
            .iter()
            .any(|r| r.plan_id.as_deref() == Some(plan))
    };
    if view.result_plans_error
        || view
            .result_plans
            .iter()
            .any(|p| !p.plan.is_final && !delivered(&p.plan.id))
    {
        reasons.push(ReportOnly::PlansPending);
    }
    if view.results.iter().any(|r| r.kind == ResultKind::Final) {
        reasons.push(ReportOnly::FinalRecorded);
    }
    reasons
}

/// 32 lowercase hex digits taken from the content of a return. The state of the card is not in
/// it, so a retry finds the same result whether it was recorded as final or as a report.
fn return_key(summary: &str, checked: Option<&str>, link: Option<&str>, finish: bool) -> String {
    let mut hash = Sha256::new();
    hash.update(b"return");
    for part in [Some(summary), checked, link] {
        hash.update([0]);
        hash.update(part.unwrap_or("").as_bytes());
    }
    hash.update([0, u8::from(finish)]);
    hash.finalize()[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
