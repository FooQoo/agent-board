//! Reading and saving the two documents of a project.
//!
//! The agents and the connections of a project are records in the database, named by the paths
//! their files had: `agents.json` and `.internal/connections.json`.

use super::*;
use crate::business::store::records::{self, Kind};

/// The project folder and the record name of a document path from [`agents_path`] or
/// [`connections_path`].
fn document_of(path: &std::path::Path) -> Option<(&std::path::Path, &'static str)> {
    if path.file_name()? == "agents.json" {
        Some((path.parent()?, "agents"))
    } else {
        Some((path.parent()?.parent()?, "connections"))
    }
}

/// Store `value` as the project document `name`, moving the project's revision.
fn save_document<T: serde::Serialize>(
    project_dir: &std::path::Path,
    name: &str,
    value: &T,
    label: &str,
) -> Result<(), CliError> {
    let mut text = serde_json::to_vec_pretty(value).map_err(|e| io::write_error(label, e))?;
    text.push(b'\n');
    records::put(project_dir, Kind::Document, name, Some(&text))
}

pub(super) fn agents_path(project_dir: &std::path::Path) -> std::path::PathBuf {
    project_dir.join("agents.json")
}

pub(super) fn connections_path(project_dir: &std::path::Path) -> std::path::PathBuf {
    project_dir.join(".internal").join("connections.json")
}

pub(super) fn load<T: serde::de::DeserializeOwned + Default>(
    shared: &std::path::Path,
    path: &std::path::Path,
) -> Result<T, CliError> {
    let label = layout::shared_label(shared, path);
    // The document is a record of the project; a missing one is an empty registry.
    let Some((project_dir, name)) = document_of(path) else {
        return Err(io::read_error(&label, "not a project document"));
    };
    let Some(bytes) = records::doc(project_dir, Kind::Document, name)? else {
        return Ok(T::default());
    };
    let text = String::from_utf8(bytes)
        .map_err(|_| io::read_error(&label, "the document is not UTF-8"))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| CliError::FileInvalid {
            file: label.clone(),
            field: String::new(),
            reason: format!("The JSON is malformed: {e}."),
        })?;
    crate::business::store::validate::check_format_version(&value, &label)?;
    serde_json::from_value(value).map_err(|e| {
        let message = e.to_string();
        CliError::FileInvalid {
            file: label,
            field: message.split('`').nth(1).unwrap_or("").to_string(),
            reason: message,
        }
    })
}

/// Save `agents.json`. Nothing else writes the file.
pub(super) fn save_agents(
    shared: &std::path::Path,
    project_dir: &std::path::Path,
    agents: &AgentsFile,
) -> Result<(), CliError> {
    let path = agents_path(project_dir);
    save_document(
        project_dir,
        "agents",
        agents,
        &layout::shared_label(shared, &path),
    )
}

/// Save `.internal/connections.json`. Nothing else writes the file, apart from
/// [`connections_change`] for a change that must commit with a message. Both save only the
/// active connections (see `revoke::kept`).
pub(super) fn save_connections(
    shared: &std::path::Path,
    project_dir: &std::path::Path,
    connections: &ConnectionsFile,
) -> Result<(), CliError> {
    let path = connections_path(project_dir);
    let label = layout::shared_label(shared, &path);
    save_document(project_dir, "connections", &kept(connections), &label)
}

/// `connections` as one change of a batch, so it commits together with the other files of the
/// batch or not at all.
pub(super) fn connections_change(
    shared: &std::path::Path,
    project_dir: &std::path::Path,
    connections: &ConnectionsFile,
) -> Result<crate::business::store::ops::save::FileChange, CliError> {
    let path = connections_path(project_dir);
    let label = layout::shared_label(shared, &path);
    let old = records::doc(project_dir, Kind::Document, "connections")?;
    let mut new =
        serde_json::to_vec_pretty(&kept(connections)).map_err(|e| io::write_error(&label, e))?;
    new.push(b'\n');
    Ok(crate::business::store::ops::save::FileChange {
        target: std::path::PathBuf::from(".internal/connections.json"),
        old,
        new: Some(new),
    })
}
