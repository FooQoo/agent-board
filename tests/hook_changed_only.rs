//! The hook adds the progress table at the start of a session, and afterwards only when the board
//! changed. The per-session state lives under the data area of a temporary home.

use std::io::Cursor;

use board_core::agent::hook;
use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, NewTask};
use chrono::Utc;

struct Fx {
    root: tempfile::TempDir,
    store: FileStore,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    store.create_project("Demo", Utc::now()).unwrap();
    Fx { root, store }
}

impl Fx {
    fn add_task(&self, title: &str) {
        let project = self.store.project_by_name("Demo").unwrap().id;
        let new = NewTask {
            title: title.into(),
            description:
                "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n".into(),
            assignee: Assignee::Ai,
            actor: Actor::Human,
            draft: None,
        };
        self.store.create_task(&project, new, Utc::now()).unwrap();
    }

    fn event(&self, event: &str, session: Option<&str>) -> Option<String> {
        let mut input = serde_json::json!({"hook_event_name": event});
        if let Some(session) = session {
            input["session_id"] = session.into();
        }
        let bytes = input.to_string();
        hook::run(
            "claude",
            &mut Cursor::new(bytes.into_bytes()),
            &self.root.path().join("shared"),
            Some("Demo"),
        )
    }

    fn state_files(&self) -> usize {
        let database = board_core::foundation::database::documents::database_in(self.root.path());
        if !database.exists() {
            return 0;
        }
        rusqlite::Connection::open(database)
            .unwrap()
            .query_row("SELECT count(*) FROM app_hook_sessions", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap() as usize
    }
}

fn has_table(output: &Option<String>) -> bool {
    output
        .as_deref()
        .is_some_and(|text| text.contains("AGBOARD_PROGRESS"))
}

#[test]
fn the_table_comes_at_the_start_and_again_only_when_the_board_changed() {
    let fx = fx();
    fx.add_task("first");
    assert!(has_table(&fx.event("SessionStart", Some("s1"))));
    // Nothing changed: no context is added, for either tool event.
    assert_eq!(fx.event("PostToolUse", Some("s1")), None);
    assert_eq!(fx.event("PostToolUseFailure", Some("s1")), None);
    // The board changed: the table is added once, then nothing again.
    fx.add_task("second");
    let changed = fx.event("PostToolUse", Some("s1"));
    assert!(has_table(&changed));
    assert!(changed.unwrap().contains("second"));
    assert_eq!(fx.event("PostToolUse", Some("s1")), None);
}

#[test]
fn each_session_is_remembered_apart_and_a_restart_delivers_again() {
    let fx = fx();
    fx.add_task("first");
    assert!(has_table(&fx.event("SessionStart", Some("s1"))));
    assert_eq!(fx.event("PostToolUse", Some("s1")), None);
    // A session that never started is told the table at its first call.
    assert!(has_table(&fx.event("PostToolUse", Some("s2"))));
    assert_eq!(fx.event("PostToolUse", Some("s2")), None);
    // A new start (resume, clear, compact) delivers the whole table again.
    assert!(has_table(&fx.event("SessionStart", Some("s1"))));
}

#[test]
fn a_call_without_a_session_id_always_gets_the_table() {
    let fx = fx();
    fx.add_task("first");
    assert!(has_table(&fx.event("PostToolUse", None)));
    assert!(has_table(&fx.event("PostToolUse", None)));
    assert_eq!(fx.state_files(), 0);
}
