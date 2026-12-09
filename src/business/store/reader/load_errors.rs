//! The new tasks a snapshot could not load: task folders the board has never saved whose files
//! keep them off the board, with the reasons the snapshot reported for them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::SystemTime;

use super::registration::task_json_registered;
use super::snapshot::ProjectSnapshot;
use crate::business::store::layout;
use crate::business::store::model::Problem;

/// One new task that could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskLoadError {
    pub task_id: i64,
    /// The task folder, relative to the project folder (`tasks/5`).
    pub path: String,
    /// Why it was not loaded, with file paths relative to the project folder.
    pub causes: Vec<Problem>,
    /// The latest change of the folder or its two files, to tell a write still in progress.
    pub modified_at: Option<SystemTime>,
}

/// The new tasks of `snapshot` that its read left out. A task counts as new when its
/// `task.json` does not carry the digest every save of the board writes; a task the board saved
/// and someone broke later is an edit of an existing task, not a new one.
pub fn new_task_load_errors(shared: &Path, snapshot: &ProjectSnapshot) -> Vec<TaskLoadError> {
    let project_dir = layout::project_dir(shared, &snapshot.project.id);
    let prefix = format!(
        "{}/",
        layout::shared_label(shared, &layout::tasks_dir(&project_dir))
    );
    let loaded: BTreeSet<i64> = snapshot.tasks.iter().map(|task| task.id).collect();
    let mut found: BTreeMap<i64, Vec<Problem>> = BTreeMap::new();
    for problem in &snapshot.problems {
        let Some(rest) = problem.file.strip_prefix(&prefix) else {
            continue;
        };
        let Some((folder, file)) = rest.split_once('/') else {
            continue;
        };
        let Some(id) = layout::parse_task_dir(folder) else {
            continue;
        };
        if loaded.contains(&id) {
            continue;
        }
        found.entry(id).or_default().push(Problem {
            file: format!("tasks/{folder}/{file}"),
            field: problem.field.clone(),
            reason: problem.reason.clone(),
        });
    }
    found
        .into_iter()
        .filter_map(|(task_id, causes)| {
            let dir = layout::task_dir(&project_dir, task_id);
            let registered = crate::business::store::records::task_doc(&project_dir, task_id)
                .ok()
                .flatten()
                .is_some_and(|bytes| task_json_registered(&bytes));
            if registered {
                return None;
            }
            let modified_at = [dir.clone(), layout::task_md(&dir)]
                .iter()
                .filter_map(|path| std::fs::metadata(path).and_then(|m| m.modified()).ok())
                .max();
            Some(TaskLoadError {
                task_id,
                path: format!("tasks/{task_id}"),
                causes,
                modified_at,
            })
        })
        .collect()
}
