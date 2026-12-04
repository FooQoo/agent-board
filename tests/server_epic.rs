//! The HTTP surface of epics, epic membership, and decision answers (AC-2 and
//! AC-5 on the API side, U6-4, U6-7, U6-9). Servers listen on port 0 in a
//! temporary data area, and the projects are made with the real CLI.

mod common;

use std::path::Path;

use common::{Running, demo_project, json_ok, run_cli};
use serde_json::{Value, json};

/// The ID of the project named "Demo".
fn project_id(home: &Path) -> String {
    json_ok(home, &["project", "ls", "--json"])["projects"][0]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

/// The protections every write needs, sent with a wrong origin, or none.
fn foreign(server: &Running) -> Vec<(String, String)> {
    let token = server.token();
    vec![
        ("Origin".into(), "http://evil.example".into()),
        ("Sec-Fetch-Site".into(), "cross-site".into()),
        ("X-Agboard-Token".into(), token),
    ]
}

#[test]
fn the_write_protections_apply_to_the_new_routes() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let pid = project_id(home.path());
    let server = Running::start(home.path());

    for (method, path, body) in [
        (
            "POST",
            format!("/api/projects/{pid}/epics"),
            Some(r#"{"id":"A-1","name":"A"}"#),
        ),
        (
            "PATCH",
            format!("/api/projects/{pid}/epics/A-1"),
            Some(r#"{"name":"B"}"#),
        ),
        (
            "PUT",
            format!("/api/projects/{pid}/tasks/1/epic"),
            Some(r#"{"epicId":null}"#),
        ),
    ] {
        let reply = server.request(
            method,
            &path,
            body,
            &foreign(&server),
            Some("application/json"),
        );
        assert_eq!(reply.status, 403, "{method} {path}");
        assert_eq!(reply.code(), "forbidden");
        let no_token = server.request(method, &path, body, &[], Some("application/json"));
        assert_eq!(no_token.status, 403, "{method} {path} without the token");
    }
    let listed = server.get(&format!("/api/projects/{pid}/epics"));
    assert_eq!(listed.status, 200);
    // Only the two default epics exist, unchanged by the refused writes.
    let listed_json = listed.json();
    let ids: Vec<&str> = listed_json["epics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|epic| epic["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        ["BUG", "ENHANCEMENT"],
        "a refused write changes nothing"
    );
    server.stop();
}

#[test]
fn an_epic_is_created_listed_read_and_changed_over_http() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let epics = format!("/api/projects/{pid}/epics");

    let rejected = server.write(
        "POST",
        &epics,
        Some(r#"{"id":"NO-CONDITIONS","name":"No conditions","acceptance":[]}"#),
    );
    assert_eq!(rejected.status, 422, "{}", rejected.body);
    let created = server.write(
        "POST",
        &epics,
        Some(r#"{"id":"file-share","name":"File share"}"#),
    );
    assert_eq!(created.status, 201, "{}", created.body);
    let epic = &created.json()["epic"];
    assert_eq!(epic["id"], "FILE-SHARE");
    assert_eq!(epic["name"], "File share");
    let color = epic["color"].as_str().unwrap();
    assert!(
        color.starts_with('#') && color.len() == 7,
        "a color is chosen when none is given: {color}"
    );
    assert_eq!(epic["document"], "");
    assert!(epic.get("acceptance").is_none());

    let listed = server.get(&epics);
    assert!(
        listed.json()["epics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|epic| epic["id"] == "FILE-SHARE"),
        "{}",
        listed.body
    );
    let one = server.get(&format!("{epics}/FILE-SHARE"));
    assert_eq!(one.status, 200);
    assert_eq!(one.json()["epic"]["name"], "File share");

    let patched = server.write(
        "PATCH",
        &format!("{epics}/FILE-SHARE"),
        Some(r##"{"name":"Shared files","color":"#22AA33"}"##),
    );
    assert_eq!(patched.status, 200, "{}", patched.body);
    assert_eq!(patched.json()["changed"], true);
    assert_eq!(patched.json()["epic"]["name"], "Shared files");
    assert_eq!(patched.json()["epic"]["color"], "#22AA33");

    let bad_color = server.write(
        "PATCH",
        &format!("{epics}/FILE-SHARE"),
        Some(r#"{"color":"red"}"#),
    );
    assert_eq!(bad_color.status, 422);
    assert_eq!(bad_color.code(), "invalid_value");

    let taken = server.write(
        "POST",
        &epics,
        Some(r#"{"id":"FILE-SHARE","name":"Again"}"#),
    );
    assert_eq!(taken.status, 409);
    assert_eq!(taken.code(), "epic_id_taken");

    let missing = server.get(&format!("{epics}/NOPE-1"));
    assert_eq!(missing.status, 404);
    assert_eq!(missing.code(), "epic_not_found");
    let malformed = server.get(&format!("{epics}/no%20good"));
    assert_eq!(malformed.status, 422);
    server.stop();
}

#[test]
fn a_task_takes_and_leaves_an_epic_over_http_and_a_person_may_change_an_archived_task() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let (code, _, err) = run_cli(
        home.path(),
        &[
            "--project",
            "Demo",
            "epic",
            "add",
            "FILE-SHARE",
            "--name",
            "File share",
            "--actor",
            "ai",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let path = format!("/api/projects/{pid}/tasks/1/epic");

    let set = server.write("PUT", &path, Some(r#"{"epicId":"FILE-SHARE"}"#));
    assert_eq!(set.status, 200, "{}", set.body);
    assert_eq!(set.json()["task"]["epicId"], "FILE-SHARE");
    assert_eq!(set.json()["task"]["epic"]["name"], "File share");

    let unknown = server.write("PUT", &path, Some(r#"{"epicId":"NOPE-1"}"#));
    assert_eq!(unknown.status, 404);
    assert_eq!(unknown.code(), "epic_not_found");

    let missing_field = server.write("PUT", &path, Some(r#"{}"#));
    assert_eq!(missing_field.status, 422, "epicId is required");

    let cleared = server.write("PUT", &path, Some(r#"{"epicId":null}"#));
    assert_eq!(cleared.status, 200);
    assert_eq!(cleared.json()["task"]["epicId"], Value::Null);

    // A task that is archived takes no AI change, but a person may change it.
    let (code, _, err) = common::run_cli_with_connection(
        home.path(),
        &common::connect_default_agent(home.path(), "Demo"),
        &[
            "--project",
            "Demo",
            "mv",
            "1",
            "done",
            "--actor",
            "ai",
            "--reason",
            "Done.",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let archived = server.write(
        "POST",
        &format!("/api/projects/{pid}/tasks/1/archive"),
        None,
    );
    assert_eq!(archived.status, 200, "{}", archived.body);
    let person = server.write("PUT", &path, Some(r#"{"epicId":"FILE-SHARE"}"#));
    assert_eq!(person.status, 200, "{}", person.body);
    assert_eq!(person.json()["task"]["epicId"], "FILE-SHARE");
    server.stop();
}

#[test]
fn an_answer_names_a_choice_or_a_note_and_an_unknown_choice_is_422() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let request_file = home.path().join("request.json");
    std::fs::write(
        &request_file,
        json!({"questions": [{"body": "Which plan?", "choices": [{"id": "proceed", "label": "Proceed"}, {"id": "revise", "label": "Revise"}]}]})
            .to_string(),
    )
    .unwrap();
    let (code, _, err) = common::run_cli_with_connection(
        home.path(),
        &common::connect_default_agent(home.path(), "Demo"),
        &[
            "--project",
            "Demo",
            "message",
            "ask",
            "--actor",
            "ai",
            "--task",
            "1",
            "--questions-json",
            &std::fs::read_to_string(request_file).unwrap(),
            "--no-wait",
            "--kind",
            "decision",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let path = format!("/api/projects/{pid}/messages/answers");
    let answer =
        |body: Value| server.write("POST", &path, Some(&json!({"answers": [body]}).to_string()));

    let unknown = answer(json!({"questionId": "Q-1", "choiceId": "nope"}));
    assert_eq!(unknown.status, 422);
    assert_eq!(unknown.code(), "choice_unknown");

    let empty = answer(json!({"questionId": "Q-1"}));
    assert_eq!(empty.status, 422, "{}", empty.body);

    let missing = answer(json!({"questionId": "Q-9", "choiceId": "proceed"}));
    assert_eq!(missing.status, 404);
    assert_eq!(missing.code(), "message_not_found");

    let answered = answer(json!({"questionId": "Q-1", "choiceId": "proceed", "text": "Go."}));
    assert_eq!(answered.status, 200, "{}", answered.body);
    assert_eq!(
        answered.json()["questions"][0]["reply"]["choiceLabel"],
        "Proceed"
    );
    let shown = json_ok(home.path(), &["--project", "Demo", "show", "1", "--json"]);
    assert_eq!(shown["task"]["agentStatus"], "idle");
    let last = shown["task"]["history"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert!(last["reason"].as_str().unwrap().contains("Go."));
    assert_eq!(last.as_object().unwrap().len(), 2);

    let again = answer(json!({"questionId": "Q-1", "choiceId": "revise"}));
    assert_eq!(again.status, 409, "{}", again.body);
    assert_eq!(again.code(), "question_answered");
    assert_eq!(again.json()["questions"][0]["reply"]["choiceId"], "proceed");
    server.stop();
}

#[test]
fn an_epic_is_deleted_over_http_and_an_epic_in_use_is_refused() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let pid = project_id(home.path());
    let server = Running::start(home.path());
    let epics = format!("/api/projects/{pid}/epics");

    for id in ["SPARE", "USED"] {
        let created = server.write(
            "POST",
            &epics,
            Some(&format!(r#"{{"id":"{id}","name":"{id}"}}"#)),
        );
        assert_eq!(created.status, 201, "{}", created.body);
    }

    // An unused epic is deleted.
    let spare = server.write("DELETE", &format!("{epics}/SPARE"), None);
    assert_eq!(spare.status, 204, "{}", spare.body);
    let gone = server.get(&format!("{epics}/SPARE"));
    assert_eq!(gone.status, 404);
    assert_eq!(gone.code(), "epic_not_found");

    // BUG and ENHANCEMENT are kept even without cards, and the reason follows the saved language.
    for id in ["BUG", "ENHANCEMENT"] {
        let kept = server.write("DELETE", &format!("{epics}/{id}"), None);
        assert_eq!(kept.status, 409, "{}", kept.body);
        assert_eq!(kept.code(), "epic_open_ended");
        assert_eq!(server.get(&format!("{epics}/{id}")).status, 200);
    }
    let saved = server.write("PUT", "/api/preferences", Some(r#"{"locale":"ja"}"#));
    assert_eq!(saved.status, 200, "{}", saved.body);
    let kept = server.write("DELETE", &format!("{epics}/BUG"), None);
    assert_eq!(kept.code(), "epic_open_ended");
    let reason = kept.json()["error"]["reason"].as_str().unwrap().to_owned();
    assert!(reason.contains("名前と色は変えられます"), "{reason}");
    let renamed = server.write(
        "PATCH",
        &format!("{epics}/BUG"),
        Some(r##"{"name":"Defects","color":"#EF4444"}"##),
    );
    assert_eq!(renamed.status, 200, "{}", renamed.body);

    // An epic that a task names is refused, and nothing changes.
    let set = server.write(
        "PUT",
        &format!("/api/projects/{pid}/tasks/1/epic"),
        Some(r#"{"epicId":"USED"}"#),
    );
    assert_eq!(set.status, 200, "{}", set.body);
    let in_use = server.write("DELETE", &format!("{epics}/USED"), None);
    assert_eq!(in_use.status, 409, "{}", in_use.body);
    assert_eq!(in_use.code(), "epic_in_use");
    assert_eq!(server.get(&format!("{epics}/USED")).status, 200);

    let missing = server.write("DELETE", &format!("{epics}/NOPE-1"), None);
    assert_eq!(missing.status, 404);
    assert_eq!(missing.code(), "epic_not_found");
    server.stop();
}
