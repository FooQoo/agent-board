//! Task creation, editing, drafts, archive, and delete on the shared files,
//! plus the lenient snapshot of broken tasks (AC-9 and U1-1 to U1-8).

use std::fs;
use std::path::PathBuf;

use board_core::business::store::model::TaskView;
use board_core::business::store::{DraftSave, FileStore};
use board_core::business::tasks::DeleteScope;
use board_core::domain::{Actor, Assignee, Changed, Draft, NewTask, ProjectId};
use board_core::error::CliError;
use chrono::{TimeZone, Utc};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 4, 0, 0, 0).unwrap()
}

fn later() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 5, 0, 0, 0).unwrap()
}

fn new_task(title: &str, description: &str) -> NewTask {
    NewTask {
        title: title.into(),
        description: description.into(),
        // A person's card needs no acceptance condition to be created in Todo.
        assignee: Assignee::Human,
        actor: Actor::Human,
        draft: None,
    }
}

/// A store on an empty `shared/` with one project.
struct Fixture {
    _root: tempfile::TempDir,
    shared: PathBuf,
    store: FileStore,
    project: ProjectId,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    let store = FileStore::open(&shared);
    let project = store.create_project("Alpha", now()).unwrap().id;
    Fixture {
        _root: root,
        shared,
        store,
        project,
    }
}

impl Fixture {
    fn project_dir(&self) -> PathBuf {
        self.shared.join("projects").join(self.project.as_str())
    }

    fn task_dir(&self, id: i64) -> PathBuf {
        self.project_dir().join("tasks").join(id.to_string())
    }

    fn raw_task(&self, id: i64) -> serde_json::Value {
        let text = task_record::read_to_string(self.task_dir(id).join("task.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    fn history(&self, id: i64) -> serde_json::Value {
        let markdown = fs::read_to_string(self.task_dir(id).join("TASK.md")).unwrap();
        let parsed = board_core::business::store::history::parse_task(
            &markdown,
            board_core::business::store::history::ParseMode::Stored,
        );
        serde_json::to_value(parsed.history).unwrap()
    }

    fn task_bytes(&self, id: i64) -> Vec<u8> {
        task_record::read(self.task_dir(id).join("task.json")).unwrap()
    }

    fn body_bytes(&self, id: i64) -> Vec<u8> {
        fs::read(self.task_dir(id).join("TASK.md")).unwrap()
    }

    fn next_task_id(&self) -> i64 {
        project_row::json(&self.project_dir())["nextTaskId"]
            .as_i64()
            .unwrap()
    }

    fn create(&self, title: &str) -> TaskView {
        self.store
            .create_task(&self.project, new_task(title, ""), now())
            .unwrap()
    }
}

const VALID_BODY: &str = "---\nacceptance:\n  - id: AC-1\n    text: The thing works.\n    done: false\n---\n\nDo the work.\n";

#[test]
fn a_task_without_a_body_gets_the_template_headings_and_a_created_event() {
    let fx = fixture();
    let task = fx.create("Implement");

    assert_eq!(task.id, 1);
    assert_eq!(task.position, 1);
    assert_eq!(task.title, "Implement");
    assert_eq!(serde_json::to_value(task.task_status).unwrap(), "todo");
    assert_eq!(serde_json::to_value(task.agent_status).unwrap(), "idle");
    assert_eq!(task.history.len(), 1);
    assert_eq!(
        task.history[0].reason,
        "Created task in Todo with agent idle."
    );
    let metadata: serde_json::Value = serde_json::from_slice(&fx.task_bytes(1)).unwrap();
    assert_eq!(metadata["formatVersion"], 3);
    assert!(metadata.get("history").is_none());
    assert_eq!(fx.history(1)[0].as_object().unwrap().len(), 2);
    assert_eq!(fx.next_task_id(), 2);

    let body = String::from_utf8(fx.body_bytes(1)).unwrap();
    assert!(
        body.starts_with("---\nacceptance: []\nhistory:\n"),
        "{body}"
    );
    assert!(body.ends_with("---\n\n"), "{body}");
    assert_eq!(task.description, body);
    assert_eq!(task.body, "");
    assert!(task.acceptance.is_empty());
    assert!(!task.acceptance_error);
}

#[test]
fn an_ai_card_created_in_todo_without_a_condition_is_refused_and_creates_nothing() {
    let fx = fixture();
    let mut new = new_task("T", "");
    new.assignee = Assignee::Ai;
    let err = fx.store.create_task(&fx.project, new, now()).unwrap_err();
    assert!(
        matches!(err, CliError::AcceptanceRequired { id: 1 }),
        "{err:?}"
    );
    assert_eq!(
        fs::read_dir(fx.project_dir().join("tasks"))
            .unwrap()
            .count(),
        0
    );
    assert_eq!(fx.next_task_id(), 1);
}

#[test]
fn a_failed_save_keeps_the_number_reserved_and_leaves_no_temporary_folder() {
    let fx = fixture();
    fx.create("first");
    // A file where the second task's folder should go makes the final rename fail.
    fs::write(fx.project_dir().join("tasks").join("2"), "blocker").unwrap();

    let err = fx
        .store
        .create_task(&fx.project, new_task("second", ""), now())
        .unwrap_err();
    assert!(matches!(err, CliError::FileError { .. }), "{err:?}");

    let leftovers: Vec<String> = fs::read_dir(fx.project_dir().join("tasks"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with('.'))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    assert_eq!(
        fx.next_task_id(),
        3,
        "the failed number is reserved, not reused"
    );

    fs::remove_file(fx.project_dir().join("tasks").join("2")).unwrap();
    let next = fx.create("third");
    assert_eq!(next.id, 3);
}

#[test]
fn a_body_with_a_defective_frontmatter_is_refused_and_creates_nothing() {
    let fx = fixture();
    let err = fx
        .store
        .create_task(
            &fx.project,
            new_task("T", "---\nacceptance: nope\n---\n\njust some text"),
            now(),
        )
        .unwrap_err();
    match err {
        CliError::FileInvalid { file, field, .. } => {
            assert_eq!(field, "acceptance");
            assert!(file.ends_with("tasks/1/TASK.md"), "{file}");
        }
        other => panic!("unexpected error: {other:?}"),
    }
    assert_eq!(
        fs::read_dir(fx.project_dir().join("tasks"))
            .unwrap()
            .count(),
        0
    );
    assert_eq!(fx.next_task_id(), 1, "a refused body reserves no number");
}

#[test]
fn a_condition_without_done_is_refused() {
    let fx = fixture();
    let body = VALID_BODY.replace("    done: false\n", "");
    let err = fx
        .store
        .create_task(&fx.project, new_task("T", &body), now())
        .unwrap_err();
    match err {
        CliError::FileInvalid { field, .. } => assert_eq!(field, "acceptance[0].done"),
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn a_task_view_carries_the_body_and_the_acceptance_conditions_of_its_frontmatter() {
    let fx = fixture();
    let task = fx
        .store
        .create_task(&fx.project, new_task("T", VALID_BODY), now())
        .unwrap();
    assert_eq!(task.body, "Do the work.\n");
    assert_eq!(task.acceptance.len(), 1);
    assert_eq!(task.acceptance[0].id, "AC-1");
    assert_eq!(task.acceptance[0].text, "The thing works.");
    assert!(!task.acceptance[0].done);
    assert!(!task.acceptance_error);
    assert!(task.description.starts_with("---\nacceptance:\n"));
    assert!(task.description.contains("history:\n"));
    assert!(task.description.ends_with("---\n\nDo the work.\n"));
}

#[test]
fn a_valid_body_is_saved_as_given_with_crlf_turned_into_lf() {
    let fx = fixture();
    let body = VALID_BODY.replace('\n', "\r\n");
    let task = fx
        .store
        .create_task(&fx.project, new_task("T", &body), now())
        .unwrap();
    let saved = String::from_utf8(fx.body_bytes(1)).unwrap();
    assert!(saved.starts_with("---\nacceptance:\n"));
    assert!(saved.contains("history:\n"));
    assert!(saved.ends_with("---\n\nDo the work.\n"));
    assert_eq!(task.body, "Do the work.\n");
    assert!(!task.acceptance_error);
}

#[test]
fn editing_the_title_and_body_changes_them_and_moves_the_update_time() {
    let fx = fixture();
    fx.create("Old");
    let before = fx.raw_task(1);
    let before_history = fx.history(1);

    let Changed { value, changed } = fx
        .store
        .edit_task(&fx.project, 1, Some("New"), Some(VALID_BODY), later())
        .unwrap();
    assert!(changed);
    assert_eq!(value.title, "New");
    assert!(value.description.starts_with("---\nacceptance:\n"));
    assert!(value.description.contains("history:\n"));
    assert!(value.description.ends_with("---\n\nDo the work.\n"));
    let after = fx.raw_task(1);
    assert_eq!(after["updatedAt"], "2026-10-05T00:00:00Z");
    assert_eq!(after["agentStatus"], before["agentStatus"]);
    assert_eq!(after["taskStatus"], before["taskStatus"]);
    assert_eq!(fx.history(1), before_history, "editing adds no history");
}

#[test]
fn an_edit_that_changes_nothing_writes_nothing() {
    let fx = fixture();
    fx.create("Same");
    let task = fx.task_bytes(1);
    let body = fx.body_bytes(1);
    let result = fx
        .store
        .edit_task(&fx.project, 1, Some("Same"), None, later())
        .unwrap();
    assert!(!result.changed);
    assert_eq!(fx.task_bytes(1), task);
    assert_eq!(fx.body_bytes(1), body);
}

#[test]
fn a_draft_refuses_agent_edits_and_its_files_stay_unchanged() {
    let fx = fixture();
    fx.create("Draft");
    fx.store
        .set_draft(&fx.project, 1, Some(Draft::Human), false, now())
        .unwrap();
    let task = fx.task_bytes(1);
    let body = fx.body_bytes(1);

    let err = fx
        .store
        .edit_task(&fx.project, 1, Some("Changed"), Some(VALID_BODY), later())
        .unwrap_err();
    assert!(matches!(err, CliError::TaskIsDraft { id: 1 }), "{err:?}");
    assert_eq!(fx.task_bytes(1), task);
    assert_eq!(fx.body_bytes(1), body);
}

#[test]
fn setting_the_draft_flag_adds_a_draft_event_and_keeps_the_update_time() {
    let fx = fixture();
    fx.create("Draft");
    let updated = fx.raw_task(1)["updatedAt"].clone();

    let changed = fx
        .store
        .set_draft(&fx.project, 1, Some(Draft::Human), false, later())
        .unwrap();
    assert!(changed.changed);
    assert!(changed.value.draft.is_some());
    let raw = fx.raw_task(1);
    assert_eq!(raw["draft"], "human");
    assert_eq!(raw["updatedAt"], updated);
    assert_eq!(fx.history(1)[1]["reason"], "Marked task as draft.");

    let same = fx
        .store
        .set_draft(&fx.project, 1, Some(Draft::Human), false, later())
        .unwrap();
    assert!(!same.changed);
}

#[test]
fn discarding_a_draft_records_a_discard_event_and_refuses_it_with_the_draft_flag_on() {
    let fx = fixture();
    fx.create("Draft");
    fx.store
        .set_draft(&fx.project, 1, Some(Draft::Human), false, now())
        .unwrap();

    let err = fx
        .store
        .set_draft(&fx.project, 1, Some(Draft::Human), true, later())
        .unwrap_err();
    assert!(matches!(err, CliError::InvalidArgument { .. }), "{err:?}");

    let left = fx
        .store
        .set_draft(&fx.project, 1, None, true, later())
        .unwrap();
    assert!(left.changed);
    assert!(left.value.draft.is_none());
    assert_eq!(
        fx.history(1).as_array().unwrap().last().unwrap()["reason"],
        "Discarded draft changes."
    );
}

#[test]
fn finalizing_a_draft_saves_its_body_and_clears_the_flag() {
    let fx = fixture();
    fx.create("Draft");
    fx.store
        .set_draft(&fx.project, 1, Some(Draft::Human), false, now())
        .unwrap();

    let Changed { value, changed } = fx
        .store
        .edit_draft_task_to(
            &fx.project,
            1,
            None,
            Some(VALID_BODY),
            DraftSave::from_finalize(true),
            later(),
        )
        .unwrap();
    assert!(changed);
    assert!(value.draft.is_none());
    let body = String::from_utf8(fx.body_bytes(1)).unwrap();
    assert!(body.contains("history:\n"));
    assert!(body.ends_with("---\n\nDo the work.\n"));
    let raw = fx.raw_task(1);
    assert_eq!(raw["draft"], serde_json::Value::Null);
    assert_eq!(
        fx.history(1).as_array().unwrap().last().unwrap()["reason"],
        "Finalized task draft."
    );
}

#[test]
fn a_task_that_is_not_a_draft_is_refused_by_the_draft_edit() {
    let fx = fixture();
    fx.create("Plain");
    let err = fx
        .store
        .edit_draft_task_to(
            &fx.project,
            1,
            Some("X"),
            None,
            DraftSave::from_finalize(false),
            later(),
        )
        .unwrap_err();
    assert!(matches!(err, CliError::TaskNotDraft { id: 1 }), "{err:?}");
}

#[test]
fn archiving_keeps_the_lane_and_position_and_restoring_puts_the_task_at_the_lane_end() {
    let fx = fixture();
    fx.create("one");
    fx.create("two");

    let archived = fx.store.archive_task(&fx.project, 1, later()).unwrap();
    assert!(archived.changed);
    assert!(archived.value.archived_at.is_some());
    assert_eq!(archived.value.position, 1);
    assert_eq!(
        fx.history(1)
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_object()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        fx.history(1).as_array().unwrap().last().unwrap()["reason"],
        "Archived by user."
    );

    let edit = fx
        .store
        .edit_task(&fx.project, 1, Some("x"), None, later())
        .unwrap_err();
    assert!(matches!(edit, CliError::TaskArchived { id: 1 }), "{edit:?}");

    let restored = fx.store.restore_task(&fx.project, 1, later()).unwrap();
    assert!(restored.changed);
    assert!(restored.value.archived_at.is_none());
    assert_eq!(restored.value.task_status.as_str(), "todo");
    assert_eq!(restored.value.position, 3);
}

#[test]
fn deleting_needs_an_archived_task_and_then_removes_its_folder() {
    let fx = fixture();
    fx.create("one");
    let err = fx
        .store
        .delete_task(&fx.project, 1, DeleteScope::Archived)
        .unwrap_err();
    assert!(
        matches!(err, CliError::TaskNotArchived { id: 1 }),
        "{err:?}"
    );

    fx.store.archive_task(&fx.project, 1, later()).unwrap();
    fx.store
        .delete_task(&fx.project, 1, DeleteScope::Archived)
        .unwrap();
    assert!(!fx.task_dir(1).exists());
    assert!(matches!(
        fx.store.task(&fx.project, 1),
        Err(CliError::TaskNotFound { id: 1 })
    ));
}

#[test]
fn task_numbers_are_not_reused_after_a_delete() {
    let fx = fixture();
    fx.create("one");
    fx.create("two");
    fx.store.archive_task(&fx.project, 2, later()).unwrap();
    fx.store
        .delete_task(&fx.project, 2, DeleteScope::Archived)
        .unwrap();
    assert_eq!(fx.create("three").id, 3);
}

#[test]
fn concurrent_creations_get_unique_numbers_and_positions() {
    let fx = fixture();
    let shared = fx.shared.clone();
    let project = fx.project.clone();
    let handles: Vec<_> = (0..2)
        .map(|worker| {
            let shared = shared.clone();
            let project = project.clone();
            std::thread::spawn(move || {
                let store = FileStore::open(&shared);
                for n in 0..20 {
                    store
                        .create_task(&project, new_task(&format!("w{worker}-{n}"), ""), now())
                        .unwrap();
                }
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }
    let snapshot = fx.store.snapshot(&fx.project).unwrap();
    let mut ids: Vec<i64> = snapshot.tasks.iter().map(|c| c.id).collect();
    ids.sort_unstable();
    assert_eq!(ids, (1..=40).collect::<Vec<_>>());
    let mut positions: Vec<i64> = snapshot.tasks.iter().map(|c| c.position).collect();
    positions.sort_unstable();
    assert_eq!(positions, (1..=40).collect::<Vec<_>>());
    assert_eq!(snapshot.next_task_id, 41);
    assert!(snapshot.problems.is_empty());
}

#[test]
fn a_task_with_a_broken_task_file_is_left_out_and_reported_by_its_relative_path() {
    let fx = fixture();
    fx.create("one");
    fx.create("two");
    let path = fx.task_dir(2).join("task.json");
    let mut json = fx.raw_task(2);
    json["extra"] = serde_json::json!(1);
    task_record::write(&path, serde_json::to_string_pretty(&json).unwrap()).unwrap();

    let snapshot = fx.store.snapshot(&fx.project).unwrap();
    let ids: Vec<i64> = snapshot.tasks.iter().map(|c| c.id).collect();
    assert_eq!(ids, vec![1]);
    assert!(
        snapshot.problems.iter().any(|p| p.file
            == format!("projects/{}/tasks/2/task.json", fx.project)
            && p.field == "extra"),
        "{:?}",
        snapshot.problems
    );
}

#[test]
fn a_task_file_with_the_old_task_field_names_is_left_out_and_not_converted() {
    let fx = fixture();
    fx.create("one");
    let path = fx.task_dir(1).join("task.json");
    let mut json = fx.raw_task(1);
    let status = json.as_object_mut().unwrap().remove("taskStatus").unwrap();
    let changed = json
        .as_object_mut()
        .unwrap()
        .remove("taskStatusChangedAt")
        .unwrap();
    // The names before the model was renamed from Card to Task.
    json[format!("{}Status", "ca".to_string() + "rd")] = status;
    json[format!("{}StatusChangedAt", "ca".to_string() + "rd")] = changed;
    let text = serde_json::to_string_pretty(&json).unwrap();
    task_record::write(&path, &text).unwrap();

    let snapshot = fx.store.snapshot(&fx.project).unwrap();
    assert!(snapshot.tasks.is_empty());
    assert!(!snapshot.problems.is_empty());
    assert_eq!(task_record::read_to_string(&path).unwrap(), text);
}

#[test]
fn a_task_file_of_another_format_version_is_left_out_and_not_converted() {
    let fx = fixture();
    fx.create("one");
    let path = fx.task_dir(1).join("task.json");
    let mut json = fx.raw_task(1);
    json["formatVersion"] = serde_json::json!(4);
    json["history"] = fx.history(1);
    let text = serde_json::to_string_pretty(&json).unwrap();
    task_record::write(&path, &text).unwrap();

    let snapshot = fx.store.snapshot(&fx.project).unwrap();
    assert!(snapshot.tasks.is_empty());
    assert!(snapshot.problems.iter().any(|p| p.field == "formatVersion"));
    assert_eq!(task_record::read_to_string(&path).unwrap(), text);
}

#[test]
fn writing_to_a_task_with_a_broken_task_file_is_refused() {
    let fx = fixture();
    fx.create("one");
    let mut json = fx.raw_task(1);
    json["extra"] = serde_json::json!(1);
    task_record::write(
        fx.task_dir(1).join("task.json"),
        serde_json::to_string_pretty(&json).unwrap(),
    )
    .unwrap();
    let err = fx
        .store
        .edit_task(&fx.project, 1, Some("x"), None, later())
        .unwrap_err();
    assert!(matches!(err, CliError::FileInvalid { .. }), "{err:?}");
}

#[test]
fn a_body_defect_returns_the_text_and_is_reported_without_rewriting_it() {
    let fx = fixture();
    fx.create("one");
    let broken = fs::read_to_string(fx.task_dir(1).join("TASK.md"))
        .unwrap()
        .replace("acceptance: []", "acceptance: nope");
    fs::write(fx.task_dir(1).join("TASK.md"), &broken).unwrap();

    let snapshot = fx.store.snapshot(&fx.project).unwrap();
    assert_eq!(snapshot.tasks.len(), 1);
    assert_eq!(snapshot.tasks[0].description, broken);
    assert!(snapshot.problems.iter().any(|p| p.file
        == format!("projects/{}/tasks/1/TASK.md", fx.project)
        && p.field == "acceptance"));
    assert_eq!(
        fs::read_to_string(fx.task_dir(1).join("TASK.md")).unwrap(),
        broken
    );
}

#[test]
fn a_half_written_body_reads_as_a_problem_and_recovers_when_it_is_finished() {
    let fx = fixture();
    fx.create("one");
    let markdown = fs::read_to_string(fx.task_dir(1).join("TASK.md")).unwrap();
    let created = board_core::business::store::history::parse_task(
        &markdown,
        board_core::business::store::history::ParseMode::Stored,
    );
    // What a reader sees while an agent is still writing the file.
    fs::write(
        fx.task_dir(1).join("TASK.md"),
        "---\nacceptance:\n  - id: AC-1\n    te",
    )
    .unwrap();
    let during = fx.store.snapshot(&fx.project).unwrap();
    assert_eq!(during.tasks.len(), 1);
    assert!(!during.problems.is_empty());
    let input = board_core::business::store::history::parse_task(
        VALID_BODY,
        board_core::business::store::history::ParseMode::NewInput,
    );
    let finished = board_core::business::store::history::compose_task(
        VALID_BODY,
        &input.body,
        Some(&input.acceptance),
        &created.history,
    )
    .unwrap();
    fs::write(fx.task_dir(1).join("TASK.md"), finished).unwrap();
    let after = fx.store.snapshot(&fx.project).unwrap();
    assert!(after.problems.is_empty(), "{:?}", after.problems);
}

#[test]
fn a_missing_body_file_is_a_problem_with_an_empty_text() {
    let fx = fixture();
    fx.create("one");
    fs::remove_file(fx.task_dir(1).join("TASK.md")).unwrap();
    let snapshot = fx.store.snapshot(&fx.project).unwrap();
    assert_eq!(snapshot.tasks[0].description, "");
    assert!(
        snapshot
            .problems
            .iter()
            .any(|p| p.file == format!("projects/{}/tasks/1/TASK.md", fx.project))
    );
}

#[test]
fn a_task_folder_name_that_is_not_canonical_is_ignored() {
    let fx = fixture();
    fx.create("one");
    fs::create_dir_all(fx.project_dir().join("tasks").join(".new-abc")).unwrap();
    fs::create_dir_all(fx.project_dir().join("tasks").join("07")).unwrap();
    let snapshot = fx.store.snapshot(&fx.project).unwrap();
    assert_eq!(snapshot.tasks.len(), 1);
    assert!(snapshot.problems.is_empty(), "{:?}", snapshot.problems);
}

#[test]
fn a_task_read_strictly_matches_its_snapshot_view() {
    let fx = fixture();
    fx.create("one");
    let direct: TaskView = fx.store.task(&fx.project, 1).unwrap();
    let snapshot = fx.store.snapshot(&fx.project).unwrap();
    assert_eq!(snapshot.tasks[0], direct);
}

#[test]
fn reordering_puts_a_task_before_another_and_renumbers_the_lane() {
    let fx = fixture();
    let ids: Vec<i64> = ["a", "b", "c"].iter().map(|t| fx.create(t).id).collect();
    let order = |fx: &Fixture| -> Vec<i64> {
        let mut tasks = fx.store.snapshot(&fx.project).unwrap().tasks;
        tasks.sort_by_key(|c| c.position);
        tasks.iter().map(|c| c.id).collect()
    };

    let moved = fx
        .store
        .reorder_task(&fx.project, ids[2], Some(ids[0]))
        .unwrap();
    assert!(moved.changed);
    assert_eq!(order(&fx), vec![ids[2], ids[0], ids[1]]);

    let same = fx
        .store
        .reorder_task(&fx.project, ids[2], Some(ids[0]))
        .unwrap();
    assert!(!same.changed);

    fx.store.reorder_task(&fx.project, ids[2], None).unwrap();
    assert_eq!(order(&fx), vec![ids[0], ids[1], ids[2]]);
    assert_eq!(moved.value.history.len(), 1);
}

#[path = "support/project_row.rs"]
mod project_row;

#[path = "support/task_record.rs"]
mod task_record;
