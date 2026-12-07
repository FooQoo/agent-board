//! The notes that go into the first instruction of a session the board starts: every note of
//! the card that has not been delivered yet.

use crate::business::decisions::record::{DeliveryWay, NoteState, RequestStatus, RequestView};
use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::error::CliError;

/// The notes of the card that wait for delivery, oldest first.
pub(crate) fn pending_notes(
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

/// Record notes delivered once their text has reached the agent (in the brief of a run, or
/// live). The delivery stands either way. A note withdrawn meanwhile needs no mark; any other
/// failure leaves the note pending, so the agent's hook would hand it over a second time: it is
/// logged, and the ids of the notes left unmarked come back.
pub(crate) fn mark_delivered(
    files: &FileStore,
    project: &ProjectId,
    notes: &[RequestView],
    way: DeliveryWay,
) -> Vec<String> {
    let mut unmarked = Vec::new();
    for note in notes {
        match files.mark_note_delivered(project, &note.id, way, crate::clock::now()) {
            Ok(_) | Err(CliError::RequestWithdrawn { .. }) => {}
            Err(error) => {
                eprintln!(
                    "note delivery: {} of project {} reached the agent but stays pending: {error}",
                    note.id,
                    project.as_str()
                );
                unmarked.push(note.id.clone());
            }
        }
    }
    unmarked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business::decisions::SendRequestInput;
    use crate::domain::{Actor, Assignee, NewTask};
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
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\nWork.\n".into(),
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
                        agent_id: None,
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

        for note in &pending {
            files
                .mark_note_delivered(&project, &note.id, DeliveryWay::Brief, Utc::now())
                .unwrap();
        }
        assert!(pending_notes(&files, &project, 1).is_empty());
        for note in files.card_notes(&project, 1).unwrap() {
            let d = note.delivery.unwrap();
            assert_eq!(d.state, NoteState::Delivered);
            assert_eq!(d.way, Some(DeliveryWay::Brief));
        }
    }
}

#[cfg(test)]
mod mark_tests {
    use super::*;
    use crate::business::decisions::SendRequestInput;
    use crate::domain::{Actor, Assignee, NewTask};
    use chrono::Utc;

    #[test]
    fn a_note_that_could_not_be_marked_is_reported_and_a_withdrawn_one_is_not() {
        let root = tempfile::tempdir().unwrap();
        let files = FileStore::open(&root.path().join("shared"));
        let project = files.create_project("Notes", Utc::now()).unwrap().id;
        files
            .create_task(
                &project,
                NewTask {
                    title: "Card".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\nWork.\n".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                Utc::now(),
            )
            .unwrap();
        for text in ["Kept.", "Withdrawn."] {
            files
                .send_request(
                    &project,
                    SendRequestInput {
                        text: text.into(),
                        images: vec![],
                        target: Some(1),
                        agent_id: None,
                    },
                    Utc::now(),
                )
                .unwrap();
        }
        let mut notes = pending_notes(&files, &project, 1);
        files
            .withdraw_message(&project, &notes[1].id, Actor::Human, Utc::now())
            .unwrap();
        // A note whose file is gone cannot be marked.
        let mut missing = notes[0].clone();
        missing.id = "Q-999".into();
        notes.push(missing);

        let unmarked = mark_delivered(&files, &project, &notes, DeliveryWay::Live);
        assert_eq!(unmarked, ["Q-999"]);
        assert!(pending_notes(&files, &project, 1).is_empty());
    }
}
