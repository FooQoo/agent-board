use super::*;

fn start_task(f: &Fixture, title: &str) -> i64 {
    let id = f.task(title, Assignee::Ai, OPEN, false);
    f.store
        .move_work_task(
            &f.project,
            id,
            Column::Doing,
            ChangeContext {
                actor: Actor::Ai,
                reason: "Start".into(),
            },
            at(2),
        )
        .unwrap();
    f.final_result(id, at(2));
    id
}

#[test]
fn direct_task_file_updates_are_rechecked_and_existing_done_is_not_reopened() {
    let f = Fixture::new();
    let id = f.task("Edited externally", Assignee::Ai, OPEN, false);
    f.final_result(id, at(1));
    f.replace_description(id, COMPLETE);
    assert!(f.store.auto_complete_all(at(2)).unwrap());

    f.replace_description(id, &OPEN.replace("Work.", "Work, rewritten."));
    assert!(f.store.auto_complete_all(at(3)).unwrap());
    let task = f.store.task(&f.project, id).unwrap();
    assert_eq!(task.task_status, Column::Done);
    assert!(!task.external_edit);
    assert!(
        task.history
            .iter()
            .all(|entry| !entry.reason.contains("updated directly"))
    );

    f.replace_description(id, &OPEN.replace("AC-2", "AC-3"));
    assert!(f.store.auto_complete_all(at(4)).unwrap());
    let task = f.store.task(&f.project, id).unwrap();
    assert_eq!(task.task_status, Column::Done);
    assert!(task.external_edit);
    assert_eq!(
        task.history
            .iter()
            .filter(|entry| entry.reason.contains("updated directly"))
            .count(),
        1
    );
    let view = f.store.task(&f.project, id).unwrap();
    let version = crate::file_store::detail_version::task_versions(&view).document;
    let confirmed = f
        .store
        .confirm_external_edit(&f.project, id, &version)
        .unwrap();
    assert!(!confirmed.external_edit);
}

#[test]
fn stale_external_edit_confirmation_conflicts_with_a_new_document_revision() {
    let f = Fixture::new();
    let id = start_task(&f, "Direct edit");
    f.replace_description(id, &OPEN.replace("Second", "Revised condition"));
    assert!(f.store.auto_complete_all(at(3)).unwrap());
    let shown = f.store.task(&f.project, id).unwrap();
    let version = crate::file_store::detail_version::task_versions(&shown).document;

    f.replace_description(
        id,
        &OPEN
            .replace("Second", "Revised condition")
            .replace("Work.", "Work, newer edit."),
    );
    assert!(matches!(
        f.store.confirm_external_edit(&f.project, id, &version),
        Err(crate::error::CliError::TaskDocumentChanged { .. })
    ));
    assert!(f.store.task(&f.project, id).unwrap().external_edit);
}

#[test]
fn direct_edit_in_doing_is_recorded_and_blocks_automatic_completion() {
    let f = Fixture::new();
    let id = start_task(&f, "Direct edit");
    f.replace_description(id, &COMPLETE.replace("Second", "Revised condition"));
    assert!(f.store.auto_complete_all(at(3)).unwrap());
    assert!(!f.store.auto_complete_all(at(4)).unwrap());
    let task = f.store.task(&f.project, id).unwrap();
    assert_eq!(task.task_status, Column::Doing);
    assert!(task.external_edit);
    assert_eq!(
        task.history
            .iter()
            .filter(|entry| entry.reason.contains("updated directly"))
            .count(),
        1
    );
}

#[test]
fn saving_before_the_watcher_flags_only_condition_changes() {
    let f = Fixture::new();
    let id = start_task(&f, "Direct edit before save");

    f.replace_description(id, &OPEN.replace("Work.", "Work, rewritten."));
    let task = f
        .store
        .add_history(&f.project, id, Some("Progress"), at(3))
        .unwrap();
    assert!(!task.external_edit);

    f.replace_description(id, &COMPLETE.replace("Second", "Revised condition"));
    let task = f
        .store
        .add_history(&f.project, id, Some("More progress"), at(4))
        .unwrap();
    assert!(task.external_edit);
    assert_eq!(
        task.history
            .iter()
            .filter(
                |entry| entry.reason == "The task file was updated directly; review is required."
            )
            .count(),
        1
    );
    assert!(!f.store.auto_complete_all(at(5)).unwrap());
}

#[test]
fn direct_edit_in_todo_is_accepted_and_can_complete() {
    let f = Fixture::new();
    let id = f.task("Planning edit", Assignee::Ai, OPEN, false);
    f.final_result(id, at(1));
    f.replace_description(id, &COMPLETE.replace("Second", "Revised condition"));
    assert!(f.store.auto_complete_all(at(2)).unwrap());
    assert_eq!(
        f.store.task(&f.project, id).unwrap().task_status,
        Column::Done
    );
}

#[test]
fn a_direct_edit_of_only_checkboxes_in_doing_completes_the_card_without_review() {
    let f = Fixture::new();
    let id = start_task(&f, "Checkbox edit");
    f.replace_description(id, COMPLETE);
    assert!(f.store.auto_complete_all(at(3)).unwrap());
    let task = f.store.task(&f.project, id).unwrap();
    assert_eq!(task.task_status, Column::Done);
    assert!(!task.external_edit);
    assert!(
        !task
            .history
            .iter()
            .any(|entry| entry.reason.contains("updated directly"))
    );
}

#[test]
fn a_direct_body_edit_in_doing_keeps_automatic_completion_eligible() {
    let f = Fixture::new();
    let id = start_task(&f, "Body edit");

    f.replace_description(id, &OPEN.replace("Work.", "Work, rewritten."));
    assert!(f.store.auto_complete_all(at(3)).unwrap());
    let task = f.store.task(&f.project, id).unwrap();
    assert_eq!(task.task_status, Column::Doing);
    assert!(!task.external_edit);
    assert!(
        task.history
            .iter()
            .all(|entry| !entry.reason.contains("updated directly"))
    );

    f.replace_description(id, &COMPLETE.replace("Work.", "Work, with results."));
    assert!(f.store.auto_complete_all(at(4)).unwrap());
    let task = f.store.task(&f.project, id).unwrap();
    assert_eq!(task.task_status, Column::Done);
    assert!(!task.external_edit);
    assert!(
        task.history
            .iter()
            .all(|entry| !entry.reason.contains("updated directly"))
    );
}

#[test]
fn acceptance_digest_tracks_only_condition_ids_and_texts() {
    use super::super::super::save::acceptance_digest;
    let digest = |text: &str| acceptance_digest(text.as_bytes());
    assert_eq!(digest(OPEN), digest(COMPLETE));
    assert_eq!(digest(OPEN), digest(&OPEN.replace('\n', "\r\n")));
    assert_eq!(digest(OPEN), digest(&OPEN.replace("Work.", "Other.")));
    assert_eq!(
        digest(OPEN),
        digest(&OPEN.replace("acceptance:", "metadata: changed\nacceptance:"))
    );
    assert_ne!(digest(OPEN), digest(&OPEN.replace("Second", "Third")));
    assert_ne!(digest(OPEN), digest(&OPEN.replace("AC-2", "AC-3")));
    assert_ne!(digest(OPEN), digest("Work."));
    assert_eq!(digest(&OPEN.replace("done: false", "done: invalid")), None);
}

#[test]
fn watcher_reconciliation_bootstraps_acceptance_digest_without_touching_task_markdown() {
    let f = Fixture::new();
    let id = f.task("Unchanged", Assignee::Ai, OPEN, false);
    let markdown_path = f.path(id);
    let dir = markdown_path.parent().unwrap();
    let metadata_path = dir.join("task.json");
    let markdown = std::fs::read(&markdown_path).unwrap();
    let mut metadata: crate::file_store::model::TaskMetadata =
        serde_json::from_slice(&std::fs::read(&metadata_path).unwrap()).unwrap();
    metadata.acceptance_digest = None;
    let mut json = serde_json::to_value(&metadata).unwrap();
    json["shapeDigest"] = serde_json::json!("v2:legacy-shape-digest");
    std::fs::write(&metadata_path, serde_json::to_vec_pretty(&json).unwrap()).unwrap();

    assert!(f.store.auto_complete_all(at(2)).unwrap());
    let upgraded: crate::file_store::model::TaskMetadata =
        serde_json::from_slice(&std::fs::read(&metadata_path).unwrap()).unwrap();
    assert_eq!(
        upgraded.content_digest.as_deref(),
        Some(super::super::super::save::content_digest(&markdown).as_str())
    );
    assert_eq!(
        upgraded.acceptance_digest,
        super::super::super::save::acceptance_digest(&markdown)
    );
    assert_eq!(std::fs::read(&markdown_path).unwrap(), markdown);
}

#[test]
fn watcher_reconciliation_bootstraps_an_ordinary_task_once() {
    let f = Fixture::new();
    let id = f.task(
        "Ordinary task",
        Assignee::Human,
        "No acceptance conditions.",
        false,
    );
    let markdown_path = f.path(id);
    let metadata_path = markdown_path.parent().unwrap().join("task.json");
    let markdown = std::fs::read(&markdown_path).unwrap();
    let mut metadata: crate::file_store::model::TaskMetadata =
        serde_json::from_slice(&std::fs::read(&metadata_path).unwrap()).unwrap();
    metadata.content_digest = None;
    metadata.acceptance_digest = None;
    let mut json = serde_json::to_vec_pretty(&metadata).unwrap();
    json.push(b'\n');
    std::fs::write(&metadata_path, json).unwrap();

    assert!(f.store.auto_complete_all(at(2)).unwrap());
    assert!(!f.store.auto_complete_all(at(3)).unwrap());
    let saved: crate::file_store::model::TaskMetadata =
        serde_json::from_slice(&std::fs::read(&metadata_path).unwrap()).unwrap();
    assert_eq!(
        saved.content_digest.as_deref(),
        Some(super::super::super::save::content_digest(&markdown).as_str())
    );
    assert_eq!(
        saved.acceptance_digest,
        super::super::super::save::acceptance_digest(&markdown)
    );
    assert_eq!(std::fs::read(&markdown_path).unwrap(), markdown);
}

#[test]
fn generated_notes_without_a_request_follow_the_saved_language() {
    let f = Fixture::new();
    crate::foundation::preferences::PreferencesStore::new(f.store.shared_dir().parent().unwrap())
        .update(crate::foundation::preferences::Patch {
            locale: Some("ja".into()),
            theme: None,
        })
        .unwrap();
    let id = start_task(&f, "English card");
    f.replace_description(id, &COMPLETE.replace("Second", "Revised condition"));
    let task = f
        .store
        .add_history(&f.project, id, Some("More progress"), at(4))
        .unwrap();
    assert!(task.external_edit);
    assert!(
        task.history
            .iter()
            .any(|entry| entry.reason == "タスクファイルが直接更新されました。確認が必要です。")
    );

    let done = f.task("Finished English card", Assignee::Ai, OPEN, false);
    f.final_result(done, at(5));
    f.replace_description(done, COMPLETE);
    assert!(f.store.auto_complete_all(at(6)).unwrap());
    let task = f.store.task(&f.project, done).unwrap();
    let last = &task.history.last().unwrap().reason;
    assert!(last.contains("最終の成果を記録し"), "{last}");
}
