//! `GET /api/projects/{id}/summaries` and `POST …/summaries/{id}/dismiss` over HTTP, against the summaries stored in the data area's database.

mod common;

use common::{Running, demo_project};
use serde_json::json;

fn line(id: &str, to: &str, title: &str) -> String {
    format!(
        r#"{{"id":"{id}","dismissed":false,"from":"2026-11-02T10:00:00Z","to":"{to}","results":[{{"taskId":1,"title":"{title}","at":"2026-11-02T10:30:00Z"}}]}}"#
    )
}

fn database(home: &std::path::Path) -> rusqlite::Connection {
    let db = rusqlite::Connection::open(home.join(board_core::brand::DB_FILE)).unwrap();
    db.busy_timeout(std::time::Duration::from_secs(5)).unwrap();
    db
}

/// Store `lines` as the summaries of `project`, replacing any with the same id, and move the
/// summary revision as the board does.
fn put_summaries(home: &std::path::Path, project: &str, lines: &[String]) {
    let db = database(home);
    for line in lines {
        let id = serde_json::from_str::<serde_json::Value>(line).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        db.execute(
            "INSERT INTO board_summaries (project_id, id, doc) VALUES (?1, ?2, ?3)
             ON CONFLICT (project_id, id) DO UPDATE SET doc = excluded.doc",
            rusqlite::params![project, id, line],
        )
        .unwrap();
    }
    db.execute(
        "INSERT INTO board_revisions (project_id, revision) VALUES (?1, 1)
         ON CONFLICT (project_id) DO UPDATE SET revision = revision + 1",
        [format!("{project}/notify")],
    )
    .unwrap();
}

/// The stored JSON of every summary of `project`.
fn stored(home: &std::path::Path, project: &str) -> Vec<String> {
    let db = database(home);
    let mut statement = db
        .prepare("SELECT doc FROM board_summaries WHERE project_id = ?1 ORDER BY id")
        .unwrap();
    statement
        .query_map([project], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn summaries_are_listed_newest_first_and_dismissed_without_losing_the_line() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let server = Running::start(home.path());
    let projects = server.get("/api/projects").json();
    let project = projects["projects"][0]["id"].as_str().unwrap().to_string();
    let base = format!("/api/projects/{project}/summaries");

    let empty = server.get(&base);
    assert_eq!(empty.status, 200);
    assert_eq!(empty.json(), json!({"summaries": []}));

    let a = line("s-20261102T110000Z", "2026-11-02T11:00:00Z", "First");
    let b = line("s-20261102T120000Z", "2026-11-02T12:00:00Z", "Second");
    put_summaries(home.path(), &project, &[a, b]);

    let listed = server.get(&base).json();
    let ids: Vec<_> = listed["summaries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].clone())
        .collect();
    assert_eq!(
        ids,
        [json!("s-20261102T120000Z"), json!("s-20261102T110000Z")]
    );
    assert_eq!(listed["summaries"][0]["results"][0]["title"], "Second");
    assert_eq!(listed["summaries"][0]["dismissed"], false);

    let dismissed = server.write("POST", &format!("{base}/s-20261102T110000Z/dismiss"), None);
    assert_eq!(dismissed.status, 200, "{}", dismissed.body);
    assert_eq!(dismissed.json()["summary"]["dismissed"], true);
    // The list leaves it out unless asked, and the summary stays stored.
    let visible = server.get(&base).json();
    assert_eq!(visible["summaries"].as_array().unwrap().len(), 1);
    assert_eq!(visible["summaries"][0]["id"], "s-20261102T120000Z");
    let all = server.get(&format!("{base}?dismissed=include")).json();
    assert_eq!(all["summaries"].as_array().unwrap().len(), 2);
    assert_eq!(all["summaries"][1]["dismissed"], true);
    assert_eq!(stored(home.path(), &project).len(), 2);

    let again = server.write("POST", &format!("{base}/s-20261102T110000Z/dismiss"), None);
    assert_eq!(again.status, 200);
    let missing = server.write("POST", &format!("{base}/s-nope/dismiss"), None);
    assert_eq!(missing.status, 404);
    assert_eq!(missing.json()["error"]["code"], "message_not_found");

    // A change of the stored summaries shows at once: the other one is dismissed outside the server.
    let flagged: Vec<String> = stored(home.path(), &project)
        .iter()
        .map(|doc| doc.replace("\"dismissed\":false", "\"dismissed\":true"))
        .collect();
    put_summaries(home.path(), &project, &flagged);
    assert!(
        server.get(&base).json()["summaries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    server.stop();
}

#[test]
fn the_list_returns_at_most_ten_newest_first_even_when_more_are_stored() {
    let home = tempfile::tempdir().unwrap();
    demo_project(home.path());
    let server = Running::start(home.path());
    let projects = server.get("/api/projects").json();
    let project = projects["projects"][0]["id"].as_str().unwrap().to_string();
    let lines: Vec<String> = (1..=12)
        .map(|h| {
            line(
                &format!("s-20261102T{h:02}0000Z"),
                &format!("2026-11-02T{h:02}:00:00Z"),
                "x",
            )
        })
        .collect();
    put_summaries(home.path(), &project, &lines);
    let base = format!("/api/projects/{project}/summaries");
    let listed = server.get(&base).json();
    let ids: Vec<_> = listed["summaries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ids.len(), 10);
    assert_eq!(ids[0], "s-20261102T120000Z");
    assert_eq!(ids[9], "s-20261102T030000Z");
    let all = server.get(&format!("{base}?dismissed=include")).json();
    assert_eq!(all["summaries"].as_array().unwrap().len(), 12);
}
