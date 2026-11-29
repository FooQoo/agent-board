//! The notes that go into the first instruction of a session the board starts: every note of
//! the card that has not been delivered yet.

use crate::domain::ProjectId;
use crate::file_store::FileStore;
use crate::file_store::qa::{DeliveryWay, NoteState, RequestStatus, RequestView};

/// The notes of the card that wait for delivery, oldest first.
pub(in crate::server::api) fn pending_notes(
    files: &FileStore,
    project: &ProjectId,
    task_id: i64,
) -> Vec<RequestView> {
    files
        .card_notes(project, task_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| {
            n.status == RequestStatus::Open
                && n.delivery
                    .as_ref()
                    .is_some_and(|d| d.state == NoteState::Pending)
        })
        .collect()
}

/// Record that these notes were delivered inside the first instruction. A note that cannot be
/// recorded stays pending and is shown again by the hook, which is safe.
pub(in crate::server::api) fn mark_delivered(
    files: &FileStore,
    project: &ProjectId,
    notes: &[RequestView],
) {
    for note in notes {
        let _ =
            files.mark_note_delivered(project, &note.id, DeliveryWay::Brief, crate::clock::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Actor, Assignee, NewTask};
    use crate::file_store::SendRequestInput;
    use chrono::Utc;

    #[test]
    fn every_pending_note_goes_into_the_brief_once_and_is_marked_brief() {
        let root = tempfile::tempdir().unwrap();
        let files = FileStore::open(&root.path().join("shared"));
        let project = files.create_project("Notes", Utc::now()).unwrap().id;
        files
            .create_task(
                &project,
                NewTask {
                    title: "Card".into(),
                    description: String::new(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                Utc::now(),
            )
            .unwrap();
        for text in ["First.", "Second.", "Third."] {
            files
                .send_request(
                    &project,
                    SendRequestInput {
                        text: text.into(),
                        images: vec![],
                        target: Some(1),
                    },
                    Utc::now(),
                )
                .unwrap();
        }
        let pending = pending_notes(&files, &project, 1);
        let texts: Vec<_> = pending.iter().map(|n| n.body.as_str()).collect();
        assert_eq!(
            texts,
            ["First.", "Second.", "Third."],
            "all of them, in order"
        );

        mark_delivered(&files, &project, &pending);
        assert!(pending_notes(&files, &project, 1).is_empty());
        for note in files.card_notes(&project, 1).unwrap() {
            let d = note.delivery.unwrap();
            assert_eq!(d.state, NoteState::Delivered);
            assert_eq!(d.way, Some(DeliveryWay::Brief));
        }
    }
}
