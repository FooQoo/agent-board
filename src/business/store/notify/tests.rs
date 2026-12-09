use super::*;
use crate::business::results::ResultInput;
use crate::domain::{Actor, Assignee, NewTask, ResultKind};
use chrono::TimeZone;

fn at(day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, day, hour, minute, 0)
        .unwrap()
}

struct Fixture {
    _root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Alpha", at(1, 0, 0)).unwrap().id;
    Fixture {
        _root: root,
        store,
        project,
    }
}

impl Fixture {
    fn task(&self, title: &str) -> i64 {
        self.store
            .create_task(
                &self.project,
                NewTask {
                    title: title.into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\nWork.\n".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                at(1, 0, 0),
            )
            .unwrap()
            .id
    }

    fn result(&self, task: i64, title: &str, when: DateTime<Utc>) {
        self.store
            .add_result(
                &self.project,
                task,
                ResultInput {
                    kind: ResultKind::Progress,
                    title: Some(title.into()),
                    summary: format!("{title} is done."),
                    link: None,
                    images: Vec::new(),
                    key: None,
                    published: None,
                    plan: None,
                },
                when,
            )
            .unwrap();
    }

    fn tasks(&self) -> Vec<TaskView> {
        self.store.snapshot(&self.project).unwrap().tasks
    }

    /// The stored JSON of every summary, by id.
    fn rows(&self) -> Vec<String> {
        rows::all(self.store.shared_dir(), self.project.as_str()).unwrap()
    }

    /// Replace the stored JSON of summary `id`, as a hand edit of the database would.
    fn put(&self, id: &str, doc: &str) {
        rows::write(self.store.shared_dir(), self.project.as_str(), |tx| {
            rows::put(tx, self.project.as_str(), id, doc).map(|()| ((), true))
        })
        .unwrap();
    }
}

fn summary(to: DateTime<Utc>, titles: &[&str]) -> Summary {
    Summary {
        id: format!("s-{}", to.format("%Y%m%dT%H%M%SZ")),
        dismissed: false,
        from: to - chrono::Duration::hours(1),
        to,
        results: titles
            .iter()
            .map(|t| SummaryResult {
                task_id: 1,
                version: Some(1),
                title: (*t).into(),
                at: to - chrono::Duration::minutes(5),
            })
            .collect(),
    }
}

#[test]
fn a_window_lists_the_results_recorded_in_it_across_tasks() {
    let f = fixture();
    let (a, b) = (f.task("A"), f.task("B"));
    f.result(a, "Before the window", at(2, 9, 0));
    f.result(a, "First", at(2, 10, 10));
    f.result(b, "Second", at(2, 10, 40));
    f.result(b, "After the window", at(2, 11, 30));
    let s = Summary::for_window(&f.tasks(), at(2, 10, 0), at(2, 11, 0)).unwrap();
    assert_eq!(s.id, "s-20261102T110000Z");
    assert!(!s.dismissed);
    let titles: Vec<_> = s
        .results
        .iter()
        .map(|r| (r.task_id, r.title.as_str()))
        .collect();
    assert_eq!(titles, [(a, "First"), (b, "Second")]);
}

#[test]
fn each_result_line_records_the_version_of_its_result() {
    let f = fixture();
    let a = f.task("A");
    f.result(a, "First", at(2, 10, 10));
    f.result(a, "Second", at(2, 10, 20));
    let s = Summary::for_window(&f.tasks(), at(2, 10, 0), at(2, 11, 0)).unwrap();
    let versions: Vec<_> = s.results.iter().map(|r| r.version).collect();
    assert_eq!(versions, [Some(1), Some(2)]);
    let json = serde_json::to_value(&s).unwrap();
    assert_eq!(json["results"][1]["version"], 2);
}

#[test]
fn a_line_written_before_versions_were_recorded_still_reads_without_one() {
    let line = r#"{"id":"s-20261102T110000Z","from":"2026-11-02T10:00:00Z","to":"2026-11-02T11:00:00Z","results":[{"taskId":4,"title":"old","at":"2026-11-02T10:30:00Z"}]}"#;
    let s: Summary = serde_json::from_str(line).unwrap();
    assert_eq!(s.results[0].version, None);
    let back = serde_json::to_value(&s).unwrap();
    assert!(back["results"][0].get("version").is_none());
}

#[test]
fn a_window_with_no_result_has_no_summary_and_writes_nothing() {
    let f = fixture();
    let a = f.task("A");
    f.result(a, "Early", at(2, 9, 0));
    assert!(Summary::for_window(&f.tasks(), at(2, 10, 0), at(2, 11, 0)).is_none());
    assert!(f.rows().is_empty());
}

#[test]
fn a_summary_is_stored_as_one_row_and_listed_newest_first() {
    let f = fixture();
    for (to, title) in [(at(2, 11, 0), "a"), (at(2, 12, 0), "b"), (at(3, 1, 0), "c")] {
        assert!(
            f.store
                .append_summary(&f.project, &summary(to, &[title]))
                .unwrap()
        );
    }
    let rows = f.rows();
    assert_eq!(rows.len(), 3);
    let line: serde_json::Value = serde_json::from_str(&rows[0]).unwrap();
    assert_eq!(line["id"], "s-20261102T110000Z");
    assert_eq!(line["dismissed"], false);
    assert_eq!(line["from"], "2026-11-02T10:00:00Z");
    assert_eq!(line["to"], "2026-11-02T11:00:00Z");
    assert_eq!(line["results"][0]["title"], "a");
    let ids: Vec<_> = f
        .store
        .summaries(&f.project)
        .unwrap()
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(
        ids,
        [
            "s-20261103T010000Z",
            "s-20261102T120000Z",
            "s-20261102T110000Z"
        ]
    );
}

#[test]
fn writing_a_window_twice_writes_it_once() {
    let f = fixture();
    let s = summary(at(2, 11, 0), &["a"]);
    assert!(f.store.append_summary(&f.project, &s).unwrap());
    assert!(!f.store.append_summary(&f.project, &s).unwrap());
    assert_eq!(f.store.summaries(&f.project).unwrap().len(), 1);
    assert_eq!(f.store.latest_summary_end(&f.project), Some(at(2, 11, 0)));
}

#[test]
fn dismissing_sets_the_flag_on_that_summary_only_and_keeps_other_fields() {
    let f = fixture();
    f.store
        .append_summary(&f.project, &summary(at(2, 11, 0), &["a"]))
        .unwrap();
    f.store
        .append_summary(&f.project, &summary(at(2, 12, 0), &["b"]))
        .unwrap();
    let first = f.rows()[0].replacen(
        "\"dismissed\":false",
        "\"dismissed\":false,\"note\":\"keep\"",
        1,
    );
    f.put("s-20261102T110000Z", &first);
    let second = f.rows()[1].clone();

    let dismissed = f
        .store
        .dismiss_summary(&f.project, "s-20261102T110000Z")
        .unwrap();
    assert!(dismissed.dismissed);
    let after = f.rows();
    assert!(after[0].contains("\"dismissed\":true") && after[0].contains("\"note\":\"keep\""));
    assert_eq!(after[1], second);

    // Dismissed summaries are still listed by the store, and dismissing again changes nothing.
    let listed = f.store.summaries(&f.project).unwrap();
    assert!(!listed[0].dismissed && listed[1].dismissed);
    assert!(
        f.store
            .dismiss_summary(&f.project, "s-20261102T110000Z")
            .unwrap()
            .dismissed
    );
    assert_eq!(f.rows(), after);
    assert_eq!(f.store.latest_summary_end(&f.project), Some(at(2, 12, 0)));
    assert!(matches!(
        f.store.dismiss_summary(&f.project, "nope"),
        Err(CliError::MessageNotFound { .. })
    ));
}

#[test]
fn a_summary_that_cannot_be_read_is_kept_and_not_listed() {
    let f = fixture();
    f.store
        .append_summary(&f.project, &summary(at(2, 11, 0), &["a"]))
        .unwrap();
    f.put("broken", "not json");
    let hand =
        r#"{"id":"hand","from":"2026-11-02T00:00:00Z","to":"2026-11-02T05:00:00Z","results":[]}"#;
    f.put("hand", hand);
    let listed = f.store.summaries(&f.project).unwrap();
    let ids: Vec<_> = listed.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["s-20261102T110000Z", "hand"]);
    assert!(!listed[1].dismissed);

    f.store
        .dismiss_summary(&f.project, "s-20261102T110000Z")
        .unwrap();
    assert!(f.rows().iter().any(|row| row == "not json"));
}

#[test]
fn a_project_that_does_not_exist_is_not_found() {
    let f = fixture();
    let other: ProjectId = "0123456789abcdef0123456789abcdef".parse().unwrap();
    assert!(matches!(
        f.store.summaries(&other),
        Err(CliError::ProjectNotFound { .. })
    ));
}

mod stock;
