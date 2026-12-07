//! The release-work card that `version add` issues: its title, conditions and planned result, and the release version
//! moving to the next listed version when the card reaches Done. Store, CLI and web paths.

mod common;

use std::fs;
use std::path::PathBuf;

use board_core::business::store::FileStore;
use board_core::business::store::history_language::HistoryLanguage;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, ProjectId};
use chrono::{DateTime, TimeZone, Utc};
use common::{Running, run_cli};

fn at(day: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, day, 3, 0, 0).unwrap()
}

fn human(reason: &str) -> ChangeContext {
    ChangeContext {
        actor: Actor::Human,
        reason: reason.into(),
    }
}

struct Fixture {
    _root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
}

fn fixture(language: Option<HistoryLanguage>) -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared")).with_history_language(language);
    let project = store.create_project("Alpha", at(4)).unwrap().id;
    Fixture {
        _root: root,
        store,
        project,
    }
}

impl Fixture {
    fn release(&self) -> Option<String> {
        self.store.project_versions(&self.project).unwrap().release
    }

    fn card(&self, version: &str) -> i64 {
        let snapshot = self.store.snapshot(&self.project).unwrap();
        snapshot
            .tasks
            .iter()
            .find(|t| t.title.contains(version))
            .unwrap()
            .id
    }

    fn done(&self, id: i64) {
        self.store
            .move_work_task_for_user(&self.project, id, Column::Done, human("Released."), at(9))
            .unwrap();
    }

    fn reasons(&self, id: i64) -> Vec<String> {
        self.store
            .task(&self.project, id)
            .unwrap()
            .history
            .into_iter()
            .map(|h| h.reason)
            .collect()
    }
}

#[test]
fn ac1_the_card_is_a_release_work_card_in_english() {
    let f = fixture(None);
    f.store.add_version(&f.project, "v1.8.0", at(5)).unwrap();
    let task = f.store.task(&f.project, f.card("v1.8.0")).unwrap();
    assert_eq!(task.title, "Release v1.8.0");
    assert_eq!(task.assignee, Assignee::Ai);
    assert_eq!(task.task_status, Column::Backlog);
    assert!(task.body.starts_with("Do the release work for v1.8.0."));
    assert!(task.body.contains("sends it to Todo"));
    assert!(task.body.contains("release version moves"));
    assert!(!task.body.contains("- [ ]"));
    assert!(!task.acceptance_error);
    let conditions: Vec<(&str, &str, bool)> = task
        .acceptance
        .iter()
        .map(|c| (c.id.as_str(), c.text.as_str(), c.done))
        .collect();
    assert_eq!(
        conditions,
        [
            (
                "AC-1",
                "The release notes in `docs/release/v1.8.0.md` are written from the template `docs/release/TEMPLATE.md`.",
                false
            ),
            (
                "AC-2",
                "The release is published, and it is confirmed that it reached users.",
                false
            ),
        ]
    );
    assert!(!task.result_plans_error);
    assert_eq!(task.result_plans.len(), 1);
    let plan = &task.result_plans[0].plan;
    assert_eq!(plan.id, "RP-1");
    assert_eq!(
        plan.content,
        "A report of the published release, with a link to it"
    );
    assert_eq!(
        plan.condition,
        "When the release is published and confirmed to have reached users"
    );
    assert!(plan.is_final);
}

#[test]
fn ac1_the_card_is_a_release_work_card_in_japanese() {
    let f = fixture(Some(HistoryLanguage::Japanese));
    f.store.add_version(&f.project, "v1.8.0", at(5)).unwrap();
    let task = f.store.task(&f.project, f.card("v1.8.0")).unwrap();
    assert_eq!(task.title, "v1.8.0 をリリースする");
    assert!(task.body.starts_with("v1.8.0 のリリース作業をする。"));
    assert!(task.body.contains("Todo に送ってから"));
    assert!(!task.body.contains("- [ ]"));
    let texts: Vec<&str> = task.acceptance.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "`docs/release/v1.8.0.md` のリリースノートが、テンプレート `docs/release/TEMPLATE.md` をもとに書かれている。",
            "リリースが公開され、利用者に届いたことが確かめられている。",
        ]
    );
    assert_eq!(task.result_plans.len(), 1);
    let plan = &task.result_plans[0].plan;
    assert_eq!(
        plan.content,
        "公開したリリースの報告と、そのリリースへのリンク"
    );
    assert_eq!(
        plan.condition,
        "リリースを公開し、利用者に届いたことを確かめたとき"
    );
    assert!(plan.is_final);
}

#[test]
fn ac1_a_quote_in_the_version_name_stays_in_the_conditions() {
    let f = fixture(None);
    f.store.add_version(&f.project, "v1'rc", at(5)).unwrap();
    let task = f.store.task(&f.project, f.card("v1'rc")).unwrap();
    assert!(!task.acceptance_error);
    assert!(task.acceptance[0].text.contains("docs/release/v1'rc.md"));
}

#[test]
fn ac2_done_advances_the_release_version_to_the_nearest_newer_listed_version() {
    let f = fixture(None);
    for v in ["v1.8.0", "v1.10.0", "v1.9.0", "v1.7.0"] {
        f.store.add_version(&f.project, v, at(5)).unwrap();
    }
    f.store
        .set_release_version(&f.project, Some("v1.8.0"), at(6))
        .unwrap();
    let id = f.card("v1.8.0");
    f.done(id);
    assert_eq!(f.release().as_deref(), Some("v1.9.0"));
    assert!(
        f.reasons(id)
            .iter()
            .any(|r| r == "Release version moved from v1.8.0 to v1.9.0.")
    );
}

#[test]
fn ac2_with_no_newer_listed_version_the_release_version_stays_and_history_says_so() {
    let f = fixture(None);
    f.store.add_version(&f.project, "v1.8.0", at(5)).unwrap();
    f.store
        .set_release_version(&f.project, Some("v1.8.0"), at(6))
        .unwrap();
    let id = f.card("v1.8.0");
    f.done(id);
    assert_eq!(f.release().as_deref(), Some("v1.8.0"));
    assert!(
        f.reasons(id)
            .iter()
            .any(|r| r == "Release version stays at v1.8.0: no newer version is listed.")
    );
}

#[test]
fn ac2_the_history_follows_the_board_language() {
    let f = fixture(Some(HistoryLanguage::Japanese));
    for v in ["v1.8.0", "v1.9.0"] {
        f.store.add_version(&f.project, v, at(5)).unwrap();
    }
    f.store
        .set_release_version(&f.project, Some("v1.8.0"), at(6))
        .unwrap();
    let id = f.card("v1.8.0");
    f.done(id);
    assert_eq!(f.release().as_deref(), Some("v1.9.0"));
    assert!(
        f.reasons(id)
            .iter()
            .any(|r| r == "リリース版を v1.8.0 から v1.9.0 に進めました。")
    );
}

#[test]
fn ac3_nothing_changes_for_another_release_version_another_lane_or_a_second_done() {
    let f = fixture(None);
    for v in ["v1.8.0", "v1.9.0", "v1.10.0"] {
        f.store.add_version(&f.project, v, at(5)).unwrap();
    }
    let id = f.card("v1.8.0");
    // The release version is another version.
    f.store
        .set_release_version(&f.project, Some("v1.9.0"), at(6))
        .unwrap();
    f.done(id);
    assert_eq!(f.release().as_deref(), Some("v1.9.0"));
    assert!(!f.reasons(id).iter().any(|r| r.contains("Release version")));
    // The card moves to a lane other than Done.
    let other = f.card("v1.9.0");
    f.store
        .move_work_task_for_user(&f.project, other, Column::Todo, human("Send."), at(7))
        .unwrap();
    f.store
        .move_work_task_for_user(&f.project, other, Column::Doing, human("Start."), at(7))
        .unwrap();
    assert_eq!(f.release().as_deref(), Some("v1.9.0"));
    // Done advances once; a second Done changes nothing.
    f.done(other);
    assert_eq!(f.release().as_deref(), Some("v1.10.0"));
    let moved = f
        .store
        .move_work_task_for_user(&f.project, other, Column::Done, human("Again."), at(9))
        .unwrap();
    assert!(!moved.changed);
    assert_eq!(f.release().as_deref(), Some("v1.10.0"));
}

#[test]
fn ac3_only_the_first_completion_can_move_the_release_version() {
    let f = fixture(None);
    f.store.add_version(&f.project, "v1.8.0", at(5)).unwrap();
    f.store
        .set_release_version(&f.project, Some("v1.8.0"), at(6))
        .unwrap();
    let id = f.card("v1.8.0");
    // 1. Done with no newer version: the release version stays.
    f.done(id);
    assert_eq!(f.release().as_deref(), Some("v1.8.0"));
    // 2. A newer version is listed.
    f.store.add_version(&f.project, "v1.9.0", at(10)).unwrap();
    // 3. The card is reopened and finished again.
    f.store
        .move_work_task_for_user(&f.project, id, Column::Todo, human("Reopen."), at(11))
        .unwrap();
    f.store
        .move_work_task_for_user(&f.project, id, Column::Done, human("Again."), at(12))
        .unwrap();
    // 4. The release version is unchanged, and the second completion is still in the history.
    assert_eq!(f.release().as_deref(), Some("v1.8.0"));
    let reasons = f.reasons(id);
    assert!(reasons.iter().any(|r| r == "Again."));
    assert!(!reasons.iter().any(|r| r.contains("moved from")));
}

fn project_id(home: &std::path::Path) -> String {
    let projects: PathBuf = home.join("shared/projects");
    fs::read_dir(projects)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .file_name()
        .to_string_lossy()
        .into_owned()
}

fn cli(home: &std::path::Path, args: &[&str]) -> serde_json::Value {
    let mut all = vec!["--project", "Demo"];
    all.extend(args);
    all.push("--json");
    common::json_ok_connected_fixture(home, &all)
}

#[test]
fn ac2_the_cli_advances_the_release_version_when_the_card_is_done() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let (code, _, err) = run_cli(h, &["project", "create", "Demo"]);
    assert_eq!(code, 0, "{err}");
    let added = cli(h, &["version", "add", "v1.8.0"]);
    assert_eq!(added["versions"][0], "v1.8.0");
    cli(h, &["version", "add", "v1.9.0"]);
    cli(h, &["version", "release", "v1.8.0"]);
    let moved = cli(
        h,
        &[
            "mv",
            "1",
            "done",
            "--actor",
            "human",
            "--reason",
            "Released.",
        ],
    );
    assert_eq!(moved["task"]["taskStatus"], "done");
    let shown = cli(h, &["version", "release"]);
    assert_eq!(shown["releaseVersion"], "v1.9.0");
    // v1.9.0 is the newest: finishing its card leaves the release version.
    cli(
        h,
        &[
            "mv",
            "2",
            "done",
            "--actor",
            "human",
            "--reason",
            "Released.",
        ],
    );
    assert_eq!(cli(h, &["version", "release"])["releaseVersion"], "v1.9.0");
}

#[test]
fn ac2_the_web_move_advances_the_release_version_when_the_card_is_done() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let (code, _, err) = run_cli(h, &["project", "create", "Demo"]);
    assert_eq!(code, 0, "{err}");
    cli(h, &["version", "add", "v1.8.0"]);
    cli(h, &["version", "add", "v1.9.0"]);
    cli(h, &["version", "release", "v1.8.0"]);
    let pid = project_id(h);
    let server = Running::start(h);
    let moved = server.write(
        "POST",
        &format!("/api/projects/{pid}/tasks/1/move"),
        Some(r#"{"taskStatus":"done","reason":"Released."}"#),
    );
    assert_eq!(moved.status, 200, "{}", moved.body);
    let versions = server.get(&format!("/api/projects/{pid}/versions"));
    assert_eq!(
        versions.json()["releaseVersion"],
        "v1.9.0",
        "{}",
        versions.body
    );
    server.stop();
}
