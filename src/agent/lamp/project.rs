//! Which board project a chat belongs to: the project whose bound folder holds the chat's
//! folder. Only the project's ID goes to the board, never the folder.

use std::path::Path;

use crate::business::store::FileStore;

/// The ID of the board project bound to a folder that holds `folder`, if any. Any failure to
/// read the bindings counts as none: the hook never fails.
pub(super) fn board_project(shared: &Path, folder: &str) -> Option<String> {
    if folder.is_empty() || !shared.is_dir() {
        return None;
    }
    let resolved = FileStore::open(shared)
        .resolve_binding_among(Path::new(folder), &[])
        .ok()??;
    Some(resolved.project.id.to_string())
}
