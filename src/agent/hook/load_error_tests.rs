//! The hook tells an approved orchestrator chat about new tasks that could not be loaded.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::Utc;

use super::*;
use crate::business::decisions::record::{Approval, ApprovalKind};
use crate::business::store::{ApprovedVia, FileStore, layout};
use crate::domain::{Actor, Assignee, NewTask};

const SECRET: &str = "orch_0123456789abcdef0123456789abcdef0123456789abcdef";
const VALID: &str =
    "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\nBody\n";

struct Fixture {
    _root: tempfile::TempDir,
    shared: PathBuf,
    store: FileStore,
    project: ProjectId,
    other: ProjectId,
}

impl Fixture {
    fn new() -> Fixture {
        let root = tempfile::tempdir().unwrap();
        let shared = root.path().join("shared");
        let store = FileStore::open(&shared);
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let other = store.create_project("Beta", Utc::now()).unwrap().id;
        store
            .create_task(
                &project,
                NewTask {
                    title: "Registered".into(),
                    description: VALID.into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                Utc::now(),
            )
            .unwrap();
        Fixture {
            _root: root,
            shared,
            store,
            project,
            other,
        }
    }

    fn project_dir(&self) -> PathBuf {
        layout::project_dir(&self.shared, &self.project)
    }

    /// Approve an orchestrator of `project` whose chat is this test process.
    fn approve(&self, project: &ProjectId) {
        let digest = crate::agent::orchestrator_identity::digest_of_secret(SECRET);
        let me = std::process::id();
        let fingerprint = crate::foundation::process::fingerprint_of(me);
        let approval = Approval {
            kind: ApprovalKind::Orchestrator,
            tool: "claude-code".into(),
            working_folder: "a-folder".into(),
            session_label: format!("claude-code {me}"),
            session_key: format!("claude-code:{me}:abcd"),
            process_pid: me,
            process_fingerprint: fingerprint.clone(),
            secret_digest: digest,
            chain: vec![fingerprint],
            phrase: "amber-birch-cedar".into(),
            refused: None,
            report: None,
        };
        let filed = self
            .store
            .file_orchestrator_request(project, approval, Utc::now())
            .unwrap();
        self.store
            .approve_orchestrator(
                project,
                &filed.question.id,
                ApprovedVia::Local,
                Utc::now(),
                &|_| Ok(false),
            )
            .unwrap();
    }

    /// Place a task folder the way another program would: a `task.json` with no digest of the
    /// board, and the given TASK.md. The files are dated back so they count as settled.
    fn place(&self, id: i64, json: Option<&str>, markdown: &str) {
        let dir = layout::task_dir(&self.project_dir(), id);
        std::fs::create_dir_all(&dir).unwrap();
        let json = json.map_or_else(|| self.external_json(id), str::to_string);
        task_record::write(layout::task_json(&dir), json).unwrap();
        std::fs::write(layout::task_md(&dir), markdown).unwrap();
        settle(&dir);
    }

    /// The `task.json` of the registered task 1, as task `id` and without the board's digests.
    fn external_json(&self, id: i64) -> String {
        let source = layout::task_json(&layout::task_dir(&self.project_dir(), 1));
        let mut value: serde_json::Value =
            serde_json::from_slice(&task_record::read(source).unwrap()).unwrap();
        let map = value.as_object_mut().unwrap();
        map.remove("contentDigest");
        map.remove("acceptanceDigest");
        map.insert("id".into(), id.into());
        map.insert("title".into(), format!("Placed {id}").into());
        serde_json::to_string_pretty(&value).unwrap()
    }

    /// Run the PostToolUse hook for project Alpha; the chat holds `SECRET`.
    fn hook(&self) -> Option<String> {
        let input = serde_json::json!({"hook_event_name": "PostToolUse"}).to_string();
        let orchestrator = |shared: &Path, project: &ProjectId| {
            FileStore::open(shared)
                .orchestrator_connection_of(project, SECRET)
                .ok()
                .flatten()
                .map(|connection| connection.id)
        };
        let mut board = None;
        let mut event = None;
        hook_output(
            "claude",
            &mut input.as_bytes(),
            &self.shared,
            Some("Alpha"),
            Include::default(),
            &orchestrator,
            &mut board,
            &mut event,
        )
    }

    /// The `AGBOARD_TASK_LOAD_ERRORS` part of the hook's context, if any.
    fn load_errors(&self) -> Option<serde_json::Value> {
        let output: serde_json::Value = serde_json::from_str(&self.hook()?).unwrap();
        let context = output["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
            .to_string();
        let (_, rest) = context.split_once("AGBOARD_TASK_LOAD_ERRORS\n")?;
        let line = rest.lines().next().unwrap();
        Some(serde_json::from_str(line).unwrap())
    }
}

/// Date a task folder and its files back past the settle time.
fn settle(dir: &Path) {
    let past = SystemTime::now() - Duration::from_secs(60);
    for path in [layout::task_json(dir), layout::task_md(dir)] {
        if path.exists() {
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(past).unwrap();
        }
    }
    let folder = std::fs::File::open(dir).unwrap();
    let _ = folder.set_modified(past);
}

#[test]
fn a_new_task_without_acceptance_is_told_once_to_the_approved_chat() {
    let fx = Fixture::new();
    fx.approve(&fx.project);
    fx.place(50, None, "No conditions here.\n");

    let told = fx.load_errors().expect("the chat is told");
    let tasks = told["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0]["taskId"], 50);
    assert_eq!(tasks[0]["path"], "tasks/50");
    let causes = tasks[0]["causes"].as_array().unwrap();
    assert!(
        causes
            .iter()
            .any(|cause| cause["file"] == "tasks/50/TASK.md"
                && cause["field"] == "acceptance"
                && cause["reason"] == crate::business::store::reader::UNREGISTERED_REASON)
    );
    assert!(!told.to_string().contains("No conditions here"));

    // The next hook does not repeat it.
    assert!(fx.load_errors().is_none());
}

#[test]
fn null_empty_and_invalid_conditions_and_a_broken_task_json_are_all_told() {
    let fx = Fixture::new();
    fx.approve(&fx.project);
    fx.place(51, None, "---\nacceptance: null\n---\n\nBody\n");
    fx.place(52, None, "---\nacceptance: []\n---\n\nBody\n");
    fx.place(53, None, "---\nacceptance: 5\n---\n\nBody\n");
    fx.place(54, Some("{ not json"), VALID);

    let told = fx.load_errors().expect("the chat is told");
    let ids: Vec<i64> = told["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|task| task["taskId"].as_i64().unwrap())
        .collect();
    assert_eq!(ids, [51, 52, 53, 54]);
    let broken = &told["tasks"][3]["causes"][0];
    assert_eq!(broken["file"], "tasks/54/task.json");
}

#[test]
fn a_fixed_task_is_registered_and_no_longer_told() {
    let fx = Fixture::new();
    fx.approve(&fx.project);
    fx.place(50, None, "No conditions here.\n");
    assert!(fx.load_errors().is_some());

    let dir = layout::task_dir(&fx.project_dir(), 50);
    std::fs::write(layout::task_md(&dir), VALID).unwrap();
    settle(&dir);
    assert!(fx.load_errors().is_none());
    let board = fx.store.board(&fx.project).unwrap();
    assert!(board.tasks.iter().any(|task| task.id == 50));
}

#[test]
fn nothing_is_told_for_good_tasks_existing_edits_or_a_folder_still_being_written() {
    let fx = Fixture::new();
    fx.approve(&fx.project);
    // A new task with a valid condition.
    fx.place(50, None, VALID);
    let placed_json = fx.external_json(60);
    // A registered task whose conditions were removed by an edit.
    let first = layout::task_dir(&fx.project_dir(), 1);
    std::fs::write(layout::task_md(&first), "No conditions any more.\n").unwrap();
    // A registered task whose task.json was broken by an edit.
    let json = layout::task_json(&first);
    let text = task_record::read_to_string(&json).unwrap();
    task_record::write(&json, format!("{text}broken")).unwrap();
    assert!(fx.load_errors().is_none());

    // A folder whose TASK.md is not written yet waits until it settles.
    let dir = layout::task_dir(&fx.project_dir(), 60);
    std::fs::create_dir_all(&dir).unwrap();
    task_record::write(layout::task_json(&dir), placed_json).unwrap();
    assert!(fx.load_errors().is_none());
    std::fs::write(layout::task_md(&dir), VALID).unwrap();
    settle(&dir);
    assert!(fx.load_errors().is_none());
}

#[test]
fn chats_that_are_not_approved_for_the_project_are_not_told() {
    let fx = Fixture::new();
    fx.place(50, None, "No conditions here.\n");
    // No approval at all.
    assert!(fx.load_errors().is_none());
    // An approval for another project.
    fx.approve(&fx.other);
    assert!(fx.load_errors().is_none());
    // An approval that was ended.
    fx.approve(&fx.project);
    assert!(
        fx.store
            .end_orchestrator_connection(&fx.project, SECRET, Utc::now())
            .unwrap()
    );
    assert!(fx.load_errors().is_none());
}

#[test]
fn the_progress_table_still_comes_with_the_notice() {
    let fx = Fixture::new();
    fx.approve(&fx.project);
    fx.place(50, None, "No conditions here.\n");
    let output = fx.hook().unwrap();
    assert!(output.contains("AGBOARD_PROGRESS"));
    assert!(output.contains("AGBOARD_TASK_LOAD_ERRORS"));
    assert!(!output.contains("AGBOARD_ERROR"));
}

use crate::business::store::records::test_fs as task_record;
