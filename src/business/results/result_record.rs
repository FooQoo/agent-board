//! Steps of recording a result that are shared by an agent's delivery and by the replay of a
//! held final result: the publication line, the image files, and the history text.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};

use super::result::{MAX_RESULT_TEXT_CHARS, PUBLISHED_PREFIX, ResultInput};
use super::result_text::{excerpt, invalid, open_final_plan, resolve_plan};
use crate::business::store::frontmatter::ResultPlan;
use crate::business::store::history_language::HistoryLanguage;
use crate::business::store::model::{AttachmentOwner, TaskFile};
use crate::business::store::ops::attachment::write_image;
use crate::domain::{
    Attachment, AttachmentInput, ProjectId, ResultKind, TaskResult, validate_version_name,
};
use crate::error::CliError;

/// Who records the result.
#[derive(Debug, Clone, Copy)]
pub(in crate::business) enum Source<'a> {
    /// An agent delivers it; the final-result gate applies.
    Agent,
    /// The board replays a held final result after the person answered. The gate does not apply
    /// and the images are the attachments with these IDs, stored when the result was held.
    Held(&'a [String]),
}

/// The summary of a publication record: the line that states the version, then the summary.
pub(super) fn published_summary(
    version: &str,
    link: Option<&str>,
    kind: ResultKind,
    summary: &str,
) -> Result<String, CliError> {
    let version = validate_version_name(version)?;
    if link.is_none() {
        return Err(invalid(
            "link",
            "A publication record needs a link to what was published.",
        ));
    }
    if kind == ResultKind::Final {
        return Err(invalid(
            "final",
            "A publication record cannot be the final result.",
        ));
    }
    let text = format!("{PUBLISHED_PREFIX} {version}\n{summary}");
    if text.chars().count() > MAX_RESULT_TEXT_CHARS {
        return Err(invalid(
            "summary",
            &format!("A summary must be 1 to {MAX_RESULT_TEXT_CHARS} characters."),
        ));
    }
    Ok(text)
}

/// Write the image files of a delivery and add them to the task's attachments. A failure removes
/// the files that were written. The caller removes them when its own save fails.
pub(super) fn store_images(
    shared: &Path,
    project_dir: &Path,
    task: &mut TaskFile,
    images: &[AttachmentInput],
    at: DateTime<Utc>,
) -> Result<(Vec<Attachment>, Vec<PathBuf>), CliError> {
    let owner = AttachmentOwner::Task(task.id);
    let mut written = Vec::new();
    let mut attachments = Vec::new();
    for image in images {
        match write_image(shared, project_dir, &owner, &task.attachments, image, at) {
            Ok((metadata, path)) => {
                task.attachments.push(metadata.clone());
                attachments.push(metadata);
                written.push(path);
            }
            Err(error) => {
                remove_files(written);
                return Err(error);
            }
        }
    }
    Ok((attachments, written))
}

pub(super) fn remove_files(paths: Vec<PathBuf>) {
    for path in paths {
        let _ = fs::remove_file(path);
    }
}

/// The history line of a recorded result.
pub(super) fn history_text(
    result: &TaskResult,
    plan_id: Option<&str>,
    language: HistoryLanguage,
) -> String {
    let note = excerpt(&result.summary);
    let version = result.version;
    let (english_kind, japanese_kind) = match result.kind {
        ResultKind::Progress => ("progress", "途中"),
        ResultKind::Final => ("final", "最終"),
    };
    let (english, japanese) = match plan_id {
        Some(plan_id) => (
            format!("Recorded {english_kind} result v{version} for plan {plan_id}: {note}"),
            format!("予定 {plan_id} の成果 v{version}（{japanese_kind}）を記録しました: {note}"),
        ),
        None => (
            format!("Recorded {english_kind} result v{version}: {note}"),
            format!("成果 v{version}（{japanese_kind}）を記録しました: {note}"),
        ),
    };
    language.text(&english, &japanese).to_owned()
}

/// The plan a result delivers and the kind it is saved with. A final result without a plan
/// delivers the final plan while it is still open, so `--final` alone completes a task whose
/// only plan is the default final one. A final plan makes the result final.
pub(super) fn bind_plan(
    shared: &Path,
    project: &ProjectId,
    id: i64,
    results: &[TaskResult],
    input: &ResultInput,
) -> Result<(Option<ResultPlan>, ResultKind), CliError> {
    let bound = match input.plan.as_deref() {
        None if input.kind == ResultKind::Final && input.published.is_none() => {
            open_final_plan(shared, project, id, results)
        }
        given => given.map(str::to_owned),
    };
    let plan = match bound.as_deref() {
        Some(plan_id) => Some(resolve_plan(
            shared,
            project,
            id,
            plan_id,
            input.kind,
            input.published.is_some(),
        )?),
        None => None,
    };
    let kind = match &plan {
        Some(plan) if plan.is_final => ResultKind::Final,
        _ => input.kind,
    };
    Ok((plan, kind))
}
