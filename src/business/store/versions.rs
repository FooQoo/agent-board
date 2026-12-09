//! The content versions of the shared files: one project's version, the catalog version, and
//! the list of project folders. The index keeps them next to its reads.

use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use sha2::{Digest, Sha256};

use super::io;
use super::layout;
use crate::domain::ProjectId;
use crate::error::CliError;

/// The catalog version of a list of `(project, version)` pairs, in the order
/// given (callers pass them in ID order).
pub fn catalog_version_of<'a>(
    projects: impl IntoIterator<Item = (&'a ProjectId, &'a str)>,
) -> String {
    let mut outer = Sha256::new();
    for (id, version) in projects {
        outer.update(id.as_str().as_bytes());
        outer.update([0]);
        outer.update(version.as_bytes());
        outer.update(b"\n");
    }
    hex_prefix(&outer.finalize())
}

/// The IDs of the project folders, in order. Only canonical folder names count.
pub fn scan_ids(shared: &Path) -> Result<Vec<ProjectId>, CliError> {
    let dir = layout::projects_dir(shared);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let label = layout::shared_label(shared, &dir);
    let entries = fs::read_dir(&dir).map_err(|e| io::read_error(&label, e))?;
    let mut ids = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| io::read_error(&label, e))?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if let Ok(id) = ProjectId::from_str(&name)
            && entry.path().is_dir()
        {
            ids.push(id);
        }
    }
    ids.sort();
    Ok(ids)
}

/// The content version of one project folder: 32 lowercase hexadecimal
/// digits. It covers the project's row in `board_projects`, `agents.json`, every epic's `epic.json` and `EPIC.md`,
/// every task's `task.json` and `TASK.md`, every question request's
/// `qa/Q-<n>/QA.md`, and the names (not the contents) of the
/// files in `assets/` and of the version files in `docs/release/`. Dot-prefixed names are skipped.
pub fn project_version(project_dir: &Path) -> String {
    let mut items: Vec<(String, Option<String>)> = Vec::new();
    if let Some(item) = row_item(project_dir) {
        items.push(item);
    }
    // The agents are a record of the project, named by the file they had.
    let agents = project_dir.join("agents.json");
    if super::records::read_any(&agents).is_some() {
        items.push(content_item(project_dir, &agents));
    }
    for (dir, files) in [
        (
            layout::epics_dir(project_dir),
            &["epic.json", "EPIC.md"][..],
        ),
        (
            layout::tasks_dir(project_dir),
            &["task.json", "TASK.md"][..],
        ),
    ] {
        for folder in child_folders(&dir) {
            for name in files {
                let path = folder.join(name);
                // A task's state and an epic's fields are records; the version covers them while they exist.
                let present = if name.ends_with(".json") {
                    super::records::read_any(&path).is_some()
                } else {
                    path.is_file()
                };
                if present {
                    items.push(content_item(project_dir, &path));
                }
            }
            for sub in ["assets"] {
                for path in child_files(&folder.join(sub)) {
                    items.push((layout::project_label(project_dir, &path), None));
                }
            }
        }
    }
    // Each message is a record; its images are files in its folder.
    let messages =
        super::records::ids(project_dir, super::records::Kind::Message).unwrap_or_default();
    for id in messages {
        let folder = crate::business::decisions::record::message_dir(project_dir, &id);
        let path = crate::business::decisions::record::message_file(&folder);
        items.push(content_item(project_dir, &path));
        for path in child_files(&crate::business::decisions::record::attachments_dir(
            &folder,
        )) {
            items.push((layout::project_label(project_dir, &path), None));
        }
    }
    // The version names count, not the files' contents: the Docs are not board data.
    for name in crate::business::versions::releases::listed_versions(project_dir) {
        items.push((format!("docs/release/{name}.md"), None));
    }
    items.sort_by(|a, b| a.0.cmp(&b.0));

    let mut outer = Sha256::new();
    for (label, digest) in items {
        outer.update(label.as_bytes());
        outer.update([0]);
        if let Some(digest) = digest {
            outer.update(digest.as_bytes());
        }
        outer.update(b"\n");
    }
    hex_prefix(&outer.finalize())
}

/// The project's row, as a label and the SHA-256 of its JSON form. A row that cannot be read
/// still counts, with a marker. A folder that is not named by a project ID has no row.
fn row_item(project_dir: &Path) -> Option<(String, Option<String>)> {
    let id = ProjectId::from_str(project_dir.file_name()?.to_str()?).ok()?;
    let shared = project_dir.parent()?.parent()?;
    let digest = match super::project_rows::read(shared, &id) {
        Ok(Some(row)) => serde_json::to_vec(&row)
            .map(|bytes| hex_full(&Sha256::digest(&bytes)))
            .unwrap_or_else(|_| "unreadable".to_string()),
        Ok(None) => "missing".to_string(),
        Err(_) => "unreadable".to_string(),
    };
    Some(("board_projects".to_string(), Some(digest)))
}

/// A file's relative label and the SHA-256 of its bytes. A file that cannot be
/// read still counts, with a marker, so its failure changes the version.
fn content_item(project_dir: &Path, path: &Path) -> (String, Option<String>) {
    let digest = match super::records::read_any(path) {
        Some(bytes) => hex_full(&Sha256::digest(&bytes)),
        None => "unreadable".to_string(),
    };
    (layout::project_label(project_dir, path), Some(digest))
}

fn child_folders(dir: &Path) -> Vec<PathBuf> {
    child_entries(dir, true)
}

fn child_files(dir: &Path) -> Vec<PathBuf> {
    child_entries(dir, false)
}

fn child_entries(dir: &Path, folders: bool) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| entry.path())
        .filter(|path| {
            if folders {
                path.is_dir()
            } else {
                path.is_file()
            }
        })
        .collect();
    found.sort();
    found
}

pub(super) fn hex_full(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The first 16 bytes of a digest as 32 lowercase hexadecimal digits.
pub(super) fn hex_prefix(digest: &[u8]) -> String {
    hex_full(&digest[..16])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_32_hex_digits_and_ignore_modification_times() {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("p");
        fs::create_dir_all(project.join("tasks/1")).unwrap();
        fs::write(project.join("agents.json"), "{}").unwrap();
        fs::write(project.join("tasks/1/TASK.md"), "text").unwrap();
        let first = project_version(&project);
        assert_eq!(first.len(), 32);

        // Rewriting the same bytes changes the file's time, not the version.
        fs::write(project.join("tasks/1/TASK.md"), "text").unwrap();
        assert_eq!(project_version(&project), first);

        fs::write(project.join("tasks/1/TASK.md"), "other").unwrap();
        assert_ne!(project_version(&project), first);
    }

    #[test]
    fn attachment_names_count_but_their_contents_do_not() {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("p");
        fs::create_dir_all(project.join("tasks/1/assets")).unwrap();
        let empty = project_version(&project);
        fs::write(project.join("tasks/1/assets/a1.png"), b"one").unwrap();
        let named = project_version(&project);
        assert_ne!(named, empty);
        fs::write(project.join("tasks/1/assets/a1.png"), b"two").unwrap();
        assert_eq!(project_version(&project), named);
    }

    #[test]
    fn messages_count_but_staging_folders_do_not() {
        let root = tempfile::tempdir().unwrap();
        let shared = root.path().join("shared");
        let project = shared
            .join("projects")
            .join("0123456789abcdef0123456789abcdef");
        fs::create_dir_all(project.join("qa/.new-1")).unwrap();
        crate::foundation::database::open(&super::layout::database_file(&shared)).unwrap();
        let empty = project_version(&project);
        fs::write(project.join("qa/.new-1/QA.md"), "{}").unwrap();
        assert_eq!(project_version(&project), empty);
        let kind = crate::business::store::records::Kind::Message;
        crate::business::store::records::put(&project, kind, "Q-1", Some(b"text")).unwrap();
        assert_ne!(project_version(&project), empty);
    }

    #[test]
    fn dot_prefixed_names_are_not_part_of_the_version() {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("p");
        fs::create_dir_all(project.join("tasks/1")).unwrap();
        fs::write(project.join("tasks/1/TASK.md"), "text").unwrap();
        let before = project_version(&project);
        fs::write(project.join("tasks/1/.TASK.md.tmp-0123"), "half").unwrap();
        assert_eq!(project_version(&project), before);
    }
}
