mod common;
#[path = "support/qa.rs"]
mod qa;

use board_core::business::store::{FileStore, history_language::HistoryLanguage};
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, RunState};
use chrono::Utc;

fn new_task(body: &str) -> NewTask {
    NewTask {
        title: "Work".into(),
        description: format!(
            "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\n{body}"
        ),
        assignee: Assignee::Ai,
        actor: Actor::Human,
        draft: None,
    }
}

#[test]
fn japanese_body_localizes_generated_operations_and_preserves_authored_reasons() {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Languages", Utc::now()).unwrap().id;
    let task = store
        .create_task(&project, new_task("作業の本文。"), Utc::now())
        .unwrap();
    assert_eq!(
        task.history[0].reason,
        "タスクを未着手に作成しました。エージェントは未稼働です。"
    );
    let id = task.id;
    let ctx = || ChangeContext {
        actor: Actor::Ai,
        reason: "".into(),
    };
    let moved = store
        .move_work_task(&project, id, Column::Doing, ctx(), Utc::now())
        .unwrap()
        .value;
    assert!(
        moved
            .history
            .last()
            .unwrap()
            .reason
            .contains("未着手から進行中に移動しました")
    );
    let running = store
        .set_agent_status(&project, id, RunState::Running, ctx(), Utc::now())
        .unwrap()
        .value;
    assert!(
        running
            .history
            .last()
            .unwrap()
            .reason
            .contains("変更しました")
    );
    let note = store.add_history(&project, id, None, Utc::now()).unwrap();
    assert!(
        note.history
            .last()
            .unwrap()
            .reason
            .contains("進捗を記録しました")
    );
    let explicit = "Keep this exact wording.";
    let note = store
        .add_history(&project, id, Some(explicit), Utc::now())
        .unwrap();
    assert_eq!(note.history.last().unwrap().reason, explicit);
    qa::ask(
        &store,
        &project,
        &[id],
        "進めますか？",
        &[("yes", "進める"), ("no", "止める")],
    );
    let pending = store.task(&project, id).unwrap();
    let reasons: Vec<&str> = pending.history.iter().map(|r| r.reason.as_str()).collect();
    assert!(
        reasons.iter().any(|r| r.starts_with("質問しました（Q-1）")),
        "{reasons:?}"
    );
    assert!(
        reasons.last().unwrap().contains("回答を待ちます"),
        "{reasons:?}"
    );
    qa::answer(&store, &project, "Q-1", Some("yes"), Some("お願いします"));
    let answered = store.task(&project, id).unwrap();
    let last = &answered.history.last().unwrap().reason;
    assert!(last.starts_with("質問に回答しました（Q-1）"), "{last}");
    assert!(last.contains("選択: 進める"), "{last}");
    let draft = store
        .set_draft(
            &project,
            id,
            Some(board_core::domain::Draft::Human),
            false,
            Utc::now(),
        )
        .unwrap()
        .value;
    assert_eq!(
        draft.history.last().unwrap().reason,
        "タスクを下書きにしました。"
    );
    let finalized = store
        .set_draft(&project, id, None, false, Utc::now())
        .unwrap()
        .value;
    assert_eq!(
        finalized.history.last().unwrap().reason,
        "下書きを確定しました。"
    );
    store
        .set_draft(
            &project,
            id,
            Some(board_core::domain::Draft::Human),
            false,
            Utc::now(),
        )
        .unwrap();
    let discarded = store
        .set_draft(&project, id, None, true, Utc::now())
        .unwrap()
        .value;
    assert_eq!(
        discarded.history.last().unwrap().reason,
        "下書きの変更を破棄しました。"
    );
    use board_core::business::store::model::NewEpic;
    use board_core::business::store::validate::EpicId;
    store
        .create_epic(
            &project,
            NewEpic {
                id: "LANG".into(),
                name: "Language".into(),
                color: None,
                draft: None,
                document: None,
            },
            Utc::now(),
        )
        .unwrap();
    let epic = store
        .set_task_epic(
            &project,
            id,
            Some(&EpicId::normalize("LANG").unwrap()),
            Actor::Ai,
            Utc::now(),
        )
        .unwrap()
        .value;
    assert_eq!(
        epic.history.last().unwrap().reason,
        "所属エピックをなしからLANGに変更しました。"
    );
    let archived = store.archive_task(&project, id, Utc::now()).unwrap().value;
    assert_eq!(
        archived.history.last().unwrap().reason,
        "ユーザーがアーカイブしました。"
    );
    let restored = store.restore_task(&project, id, Utc::now()).unwrap().value;
    assert_eq!(
        restored.history.last().unwrap().reason,
        "ユーザーが復元しました。"
    );
    store
        .move_work_task_for_user(
            &project,
            id,
            Column::Done,
            ChangeContext {
                actor: Actor::Human,
                reason: String::new(),
            },
            Utc::now(),
        )
        .unwrap();
    let bulk = store.archive_done(&project, &[id], Utc::now()).unwrap();
    assert_eq!(
        bulk.value.tasks[0].history.last().unwrap().reason,
        "ユーザーがアーカイブしました。"
    );
}

#[test]
fn request_language_is_explicit_and_does_not_leak_to_other_operations() {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Languages", Utc::now()).unwrap().id;
    let task = store
        .clone()
        .with_history_language(Some(HistoryLanguage::Japanese))
        .create_task(&project, new_task("English body."), Utc::now())
        .unwrap();
    assert!(task.history[0].reason.contains("作成しました"));
    let note = store
        .add_history(&project, task.id, None, Utc::now())
        .unwrap();
    assert!(
        note.history
            .last()
            .unwrap()
            .reason
            .starts_with("Progress note")
    );
    let jp = store
        .create_task(&project, new_task("日本語の本文。"), Utc::now())
        .unwrap();
    let note = store
        .with_history_language(Some(HistoryLanguage::English))
        .add_history(&project, jp.id, None, Utc::now())
        .unwrap();
    assert!(
        note.history
            .last()
            .unwrap()
            .reason
            .starts_with("Progress note")
    );
}

#[test]
fn browser_language_reaches_saved_history_and_invalid_headers_fall_back_to_body() {
    let root = tempfile::tempdir().unwrap();
    common::json_ok(root.path(), &["project", "create", "Demo", "--json"]);
    let running = common::Running::start(root.path());
    let project = running.get("/api/projects").json()["projects"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("/api/projects/{project}/tasks");
    for (setting, expected) in [
        ("ja", "タスクを"),
        ("en", "Created task"),
        ("unknown", "Created task"),
    ] {
        let mut headers = running.page_headers(&running.token());
        headers.push(("X-Agboard-Language".into(), setting.into()));
        let reply = running.request(
            "POST",
            &path,
            Some(r#"{"title":"Work","body":"English body.","acceptance":[{"id":"AC-1","text":"Works","done":false}],"assignee":"ai"}"#),
            &headers,
            Some("application/json"),
        );
        assert_eq!(reply.status, 201, "{}", reply.body);
        assert!(
            reply.json()["task"]["history"][0]["reason"]
                .as_str()
                .unwrap()
                .starts_with(expected)
        );
    }
}

/// Save the display language as the settings page does, in the data area that holds `shared`.
fn save_language(home: &std::path::Path, locale: &str) {
    let dir = home.join(".internal");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("preferences.json"),
        format!(
            r#"{{"formatVersion":1,"revision":1,"locale":"{locale}","theme":{{"mode":"light","accent":"blue"}}}}"#
        ),
    )
    .unwrap();
}

#[test]
fn saved_language_wins_over_request_language_and_card_text_and_follows_changes() {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Languages", Utc::now()).unwrap().id;
    save_language(root.path(), "en");
    let task = store
        .clone()
        .with_history_language(Some(HistoryLanguage::Japanese))
        .create_task(&project, new_task("日本語の本文。"), Utc::now())
        .unwrap();
    assert!(task.history[0].reason.starts_with("Created task"));
    let ctx = || ChangeContext {
        actor: Actor::Ai,
        reason: "".into(),
    };
    let moved = store
        .clone()
        .with_history_language(Some(HistoryLanguage::Japanese))
        .move_work_task(&project, task.id, Column::Doing, ctx(), Utc::now())
        .unwrap()
        .value;
    assert!(
        moved
            .history
            .last()
            .unwrap()
            .reason
            .starts_with("Moved task")
    );

    // A change of the setting applies to the next generated text, even on the same store.
    save_language(root.path(), "ja");
    let english = store
        .create_task(&project, new_task("English body."), Utc::now())
        .unwrap();
    assert!(english.history[0].reason.contains("作成しました"));
    let note = store
        .clone()
        .with_history_language(Some(HistoryLanguage::English))
        .add_history(&project, english.id, None, Utc::now())
        .unwrap();
    assert!(
        note.history
            .last()
            .unwrap()
            .reason
            .contains("進捗を記録しました")
    );
    let archived = store
        .archive_task(&project, english.id, Utc::now())
        .unwrap()
        .value;
    assert_eq!(
        archived.history.last().unwrap().reason,
        "ユーザーがアーカイブしました。"
    );
    // A reason a person or an agent wrote is kept as written.
    let kept = store
        .add_history(
            &project,
            task.id,
            Some("Keep this exact wording."),
            Utc::now(),
        )
        .unwrap();
    assert_eq!(
        kept.history.last().unwrap().reason,
        "Keep this exact wording."
    );
    let body = store.task(&project, task.id).unwrap();
    assert!(body.description.contains("日本語の本文。"));
}

#[test]
fn an_unusable_saved_setting_falls_back_to_the_request_and_the_card_text() {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Languages", Utc::now()).unwrap().id;
    save_language(root.path(), "fr");
    let task = store
        .create_task(&project, new_task("日本語の本文。"), Utc::now())
        .unwrap();
    assert!(task.history[0].reason.contains("作成しました"));
    let task = store
        .clone()
        .with_history_language(Some(HistoryLanguage::English))
        .create_task(&project, new_task("日本語の本文。"), Utc::now())
        .unwrap();
    assert!(task.history[0].reason.starts_with("Created task"));
}

#[test]
fn the_cli_follows_the_saved_language() {
    let root = tempfile::tempdir().unwrap();
    common::json_ok(root.path(), &["project", "create", "Demo", "--json"]);
    save_language(root.path(), "ja");
    let added = common::json_ok(
        root.path(),
        &[
            "--project",
            "Demo",
            "add",
            "English work",
            "--assignee",
            "human",
            "--actor",
            "human",
            "--json",
        ],
    );
    let id = added["task"]["id"].as_i64().unwrap().to_string();
    let reason = added["task"]["history"][0]["reason"].as_str().unwrap();
    assert!(reason.contains("作成しました"), "{reason}");
    save_language(root.path(), "en");
    let moved = common::json_ok(
        root.path(),
        &[
            "--project",
            "Demo",
            "mv",
            &id,
            "backlog",
            "--actor",
            "human",
            "--json",
        ],
    );
    let history = moved["task"]["history"].as_array().unwrap();
    let reason = history.last().unwrap()["reason"].as_str().unwrap();
    assert!(reason.starts_with("Moved task"), "{reason}");
}

#[test]
fn the_web_follows_the_saved_language_over_the_browser_header() {
    let root = tempfile::tempdir().unwrap();
    common::json_ok(root.path(), &["project", "create", "Demo", "--json"]);
    let running = common::Running::start(root.path());
    let project = running.get("/api/projects").json()["projects"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("/api/projects/{project}/tasks");
    for (saved, header, expected) in [("ja", "en", "タスクを"), ("en", "ja", "Created task")] {
        let mut headers = running.page_headers(&running.token());
        let saved_reply = running.request(
            "PUT",
            "/api/preferences",
            Some(&format!(r#"{{"locale":"{saved}"}}"#)),
            &headers,
            Some("application/json"),
        );
        assert_eq!(saved_reply.status, 200, "{}", saved_reply.body);
        headers.push(("X-Agboard-Language".into(), header.into()));
        let reply = running.request(
            "POST",
            &path,
            Some(r#"{"title":"Work","body":"English body.","acceptance":[{"id":"AC-1","text":"Works","done":false}],"assignee":"ai"}"#),
            &headers,
            Some("application/json"),
        );
        assert_eq!(reply.status, 201, "{}", reply.body);
        let reason = reply.json()["task"]["history"][0]["reason"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(reason.starts_with(expected), "{reason}");
    }
}
