//! The rules of a return: why it stays a report, and the key that recognizes a retry.

use sha2::{Digest, Sha256};

use super::result_return::ReturnInput;
use super::result_text::{clean_key, clean_link, clean_text};
use crate::business::store::model::TaskView;
use crate::domain::{Assignee, Column, ResultKind, RunState};
use crate::error::CliError;

/// The words of a return as the board stores them.
pub(super) struct Cleaned {
    pub summary: String,
    pub checked: Option<String>,
    pub link: Option<String>,
    pub key: String,
}

pub(super) fn clean(input: &ReturnInput) -> Result<Cleaned, CliError> {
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
    Ok(Cleaned {
        summary,
        checked,
        link,
        key,
    })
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
    /// The card is paused.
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

/// Why the return cannot be the final result, in a fixed order; empty when it can.
pub(super) fn report_only_reasons(
    view: &TaskView,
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
pub(super) fn return_key(
    summary: &str,
    checked: Option<&str>,
    link: Option<&str>,
    finish: bool,
) -> String {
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
