//! The notes a person sent to the cards of a running session, handed over by the hook at the
//! next step when no live delivery reached the session. This is the delivery way `hook`. A session
//! the board started for a card (or an epic) is handed the notes of those cards only.

use std::path::Path;

use crate::business::decisions::record::{DeliveryWay, NoteState, RequestStatus};
use crate::business::store::FileStore;
use crate::domain::{Column, ProjectId, RunState};

/// The `AGBOARD_NOTES` context for the session's agent, or `None` when no note waits. Each note
/// is shown once: it is marked delivered with way `hook` before it is returned, and a note
/// that was delivered another way (the first instruction, a resume, a live message) is never
/// shown again. A session with no connection knows no agent, so it is handed no note.
pub(super) fn take(shared: &Path, project: &ProjectId) -> Option<String> {
    let scope = crate::business::store::session_secret::session_scope(shared, project)?;
    let files = FileStore::open(shared);
    let snapshot = crate::system::runs::state::view::board(&files, project).ok()?;
    let mut shown = Vec::new();
    for task in &snapshot.tasks {
        let own = task.assignee == crate::domain::Assignee::Ai
            && task.task_status == Column::Doing
            && task.agent_status == RunState::Running
            && task.archived_at.is_none()
            && scope.owns(task.agent_id.as_deref())
            && !scope.excludes(task.id, task.epic_id.as_deref());
        if !own {
            continue;
        }
        let pending = snapshot
            .requests
            .iter()
            .filter(|r| r.target_task_id == Some(task.id) && r.status == RequestStatus::Open)
            .filter(|r| {
                r.delivery
                    .as_ref()
                    .is_some_and(|d| d.state == NoteState::Pending)
            });
        for note in pending {
            let marked = files.mark_note_delivered(
                project,
                &note.id,
                DeliveryWay::Hook,
                crate::clock::now(),
            );
            if marked.is_ok() {
                shown.push(serde_json::json!({
                    "id": note.id,
                    "taskId": task.id,
                    "text": note.body,
                    "attachments": note_images(shared, project, &note.id),
                }));
            }
        }
    }
    if shown.is_empty() {
        return None;
    }
    shown.sort_by_key(|n| {
        n["id"]
            .as_str()
            .map(crate::business::decisions::record::question_number)
    });
    let body = serde_json::json!({
        "notes": shown,
        "instruction": "The user sent these notes to your cards while you work. Follow them, \
            and acknowledge each one with `agboard message ack <id> --actor ai` once you have read it.",
    });
    Some(format!("AGBOARD_NOTES\n{body}"))
}

/// The image paths of a note, or an empty list.
fn note_images(shared: &Path, project: &ProjectId, id: &str) -> Vec<String> {
    let dir = crate::business::store::layout::project_dir(shared, project);
    let attachments = crate::business::decisions::record::attachments_dir(
        &crate::business::decisions::record::message_dir(&dir, id),
    );
    let Ok(entries) = std::fs::read_dir(attachments) else {
        return Vec::new();
    };
    let mut paths: Vec<String> = entries
        .flatten()
        .map(|e| e.path().display().to_string())
        .collect();
    paths.sort();
    paths
}
