//! Epic operations: creation under a temporary folder, the update of the
//! metadata and the document, deletion refused while tasks refer to the epic, and
//! the epic of a task. Every write holds the project's write lock.

mod edit;
mod membership;
pub(super) use membership::set_epic_in;
mod seed;

use std::path::{Path, PathBuf};

use crate::business::store::frontmatter;
use crate::business::store::io;
use crate::business::store::layout;
use crate::business::store::model::{EpicFile, EpicView};
use crate::business::store::reader;
use crate::business::store::records::{self, Kind};
use crate::business::store::transaction::FileChange;
use crate::business::store::validate::{self, EpicId};
use crate::domain::ProjectId;
use crate::error::CliError;

/// The epic folder and its record (what `epic.json` held), read strictly. A missing folder is
/// `epic_not_found`; a missing record or a defect in it is `file_unreadable` or `file_invalid`.
pub(super) fn read_epic_file(
    shared: &Path,
    project: &ProjectId,
    id: &EpicId,
) -> Result<(PathBuf, EpicFile), CliError> {
    let project_dir = reader::project_dir_checked(shared, project)?;
    let dir = layout::epic_dir(&project_dir, id);
    if !dir.is_dir() {
        return Err(CliError::EpicNotFound { id: id.to_string() });
    }
    let label = layout::shared_label(shared, &layout::epic_file(&dir));
    let bytes = records::bytes_of(&project_dir, Kind::Epic, id.as_str(), &label)?;
    let file: EpicFile = reader::parse_epic_file(&bytes, &label)?;
    match validate::check_epic(&file, id.as_str()).into_iter().next() {
        None => Ok((dir, file)),
        Some(d) => Err(CliError::FileInvalid {
            file: label,
            field: d.field,
            reason: d.reason,
        }),
    }
}

fn read_document(shared: &Path, dir: &Path) -> Result<String, CliError> {
    let path = layout::epic_document(dir);
    io::read_text(&path, &layout::shared_label(shared, &path))
}

fn view_of(file: EpicFile, document: String) -> EpicView {
    let parts = frontmatter::parse_document(&document);
    let (waves, waves_error) = match frontmatter::waves_of(&document) {
        Ok(order) => (order, false),
        Err(_) => (Vec::new(), true),
    };
    EpicView {
        id: file.id,
        name: file.name,
        color: file.color,
        draft: file.draft,
        document,
        body: parts.body,
        waves,
        waves_error,
        attachments: file.attachments,
        created_at: file.created_at,
        updated_at: file.updated_at,
        plan_request_id: file.plan_request_id,
    }
}

/// An epic as it is stored: `epic.json` and EPIC.md read together.
pub(super) fn epic_view(
    shared: &Path,
    project: &ProjectId,
    id: &EpicId,
) -> Result<EpicView, CliError> {
    let (dir, file) = read_epic_file(shared, project, id)?;
    let document = read_document(shared, &dir)?;
    Ok(view_of(file, document))
}

/// A `#RRGGBB` color that none of `used` has. The color is random; a collision
/// is drawn again, so a saved color is never handed out twice.
fn random_color<'a>(used: impl Iterator<Item = &'a str> + Clone) -> Result<String, CliError> {
    for _ in 0..1_000 {
        let hex = io::random_hex(3).map_err(|e| io::write_error("epic.json", e))?;
        let color = format!("#{}", hex.to_ascii_uppercase());
        if !used.clone().any(|saved| saved.eq_ignore_ascii_case(&color)) {
            return Ok(color);
        }
    }
    Err(io::write_error("epic.json", "no free color could be drawn"))
}

/// The record of the epic `file` as it is stored: pretty JSON with a final newline.
fn epic_json(file: &EpicFile) -> Result<Vec<u8>, CliError> {
    let label = format!("epics/{}/epic.json", file.id);
    let mut text = serde_json::to_string_pretty(file).map_err(|e| io::write_error(&label, e))?;
    text.push('\n');
    Ok(text.into_bytes())
}

/// Store the record of the epic `file` in the project folder `project_dir`, moving the revision.
pub(super) fn save_epic(project_dir: &Path, file: &EpicFile) -> Result<(), CliError> {
    records::put(
        project_dir,
        Kind::Epic,
        file.id.as_str(),
        Some(&epic_json(file)?),
    )
}

/// Store the record of the epic `file` and, when given, its new `EPIC.md` in place of the text
/// read before, as one save: both change, or neither does.
fn save_epic_and_document(
    project_dir: &Path,
    file: &EpicFile,
    document: Option<(&str, &str)>,
) -> Result<(), CliError> {
    let id = file.id.as_str();
    let mut changes = vec![FileChange {
        target: PathBuf::from(format!("epics/{id}/epic.json")),
        old: records::doc(project_dir, Kind::Epic, id)?,
        new: Some(epic_json(file)?),
    }];
    if let Some((old, new)) = document {
        changes.push(FileChange {
            target: PathBuf::from(format!("epics/{id}/EPIC.md")),
            old: Some(old.as_bytes().to_vec()),
            new: Some(new.as_bytes().to_vec()),
        });
    }
    crate::business::store::ops::save::save_changes(project_dir, changes)
}

/// The document to store: the given text with CRLF folded, or the template when
/// no text (or only whitespace) is given.
fn document_to_store(document: Option<String>) -> Result<String, CliError> {
    match document {
        Some(text) if !text.trim().is_empty() => validate::normalize_document(&text),
        _ => Ok(validate::document_template()),
    }
}
