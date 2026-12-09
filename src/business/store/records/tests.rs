use super::*;

const PROJECT: &str = "0123456789abcdef0123456789abcdef";

#[test]
fn only_a_task_epic_or_message_path_names_a_record() {
    let task = Record::in_project(PROJECT, Path::new("tasks/12/task.json"));
    assert_eq!(task, Record::of(Kind::Task, PROJECT, "12"));
    for file in [
        "tasks/12/TASK.md",
        "tasks/012/task.json",
        "tasks/0/task.json",
        "tasks/x/task.json",
        "qa/Q-01/QA.md",
        "qa/Q-1/attachments",
        "../tasks/1/task.json",
        "epics/bad id/epic.json",
        "epics/ALPHA/EPIC.md",
    ] {
        assert_eq!(Record::in_project(PROJECT, Path::new(file)), None, "{file}");
    }
    assert_eq!(
        Record::in_shared(Path::new(&format!("projects/{PROJECT}/tasks/3/task.json"))),
        Record::of(Kind::Task, PROJECT, "3")
    );
    assert_eq!(
        Record::in_project(PROJECT, Path::new("epics/ALPHA/epic.json")).map(|r| r.label()),
        Some(format!("projects/{PROJECT}/epics/ALPHA/epic.json"))
    );
    assert_eq!(
        Record::in_project(PROJECT, Path::new("qa/Q-7/QA.md")).map(|r| r.label()),
        Some(format!("projects/{PROJECT}/qa/Q-7/QA.md"))
    );
    assert_eq!(
        Record::in_shared(Path::new("other/x/tasks/3/task.json")),
        None
    );
}

#[test]
fn a_task_record_is_written_read_and_deleted() {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    let project_dir = shared.join("projects").join(PROJECT);
    std::fs::create_dir_all(project_dir.join("tasks/1")).unwrap();
    let record = Record::of(Kind::Task, PROJECT, "1").unwrap();
    let path = layout::database_file(&shared);
    database::open(&path).unwrap();
    assert_eq!(task_doc(&project_dir, 1).unwrap(), None);
    database::write(&path, |tx| record.write(tx, Some(b"{\"a\": 1}\n"))).unwrap();
    assert_eq!(
        task_doc(&project_dir, 1).unwrap().as_deref(),
        Some(&b"{\"a\": 1}\n"[..])
    );
    assert_eq!(
        read_any(&project_dir.join("tasks/1/task.json")).as_deref(),
        Some(&b"{\"a\": 1}\n"[..])
    );
    database::write(&path, |tx| record.write(tx, None)).unwrap();
    assert!(matches!(
        task_bytes(&project_dir, 1, "label"),
        Err(CliError::FileUnreadable { file, .. }) if file == "label"
    ));
}
