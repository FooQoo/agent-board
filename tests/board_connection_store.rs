//! A connection the board opens for a session it launches: no code, origin `board`, replaces an
//! earlier connection, and is revoked when the run ends.

use board_core::business::store::{ConnectionView, FileStore};
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, RunState};
use board_core::error::CliError;
use chrono::{DateTime, TimeZone, Utc};

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 29, 9, 0, 0).unwrap()
}

fn ctx(actor: Actor) -> ChangeContext {
    ChangeContext {
        actor,
        reason: String::new(),
    }
}

struct Fx {
    root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Alpha", t0()).unwrap().id;
    store
        .register_agent(
            &project,
            "Screen",
            board_core::business::store::AgentRoles::NONE,
            Some("claude-code"),
            t0(),
        )
        .unwrap();
    Fx {
        root,
        store,
        project,
    }
}

impl Fx {
    fn doing_task(&self) -> i64 {
        let id = self
            .store
            .create_task(
                &self.project,
                NewTask {
                    title: "work".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                t0(),
            )
            .unwrap()
            .id;
        self.store
            .assign_task_agent(
                &self.project,
                id,
                Some("A-1"),
                &board_core::system::runs::state::overlay_tasks,
                t0(),
            )
            .unwrap();
        self.store
            .move_work_task_for_user(&self.project, id, Column::Doing, ctx(Actor::Human), t0())
            .unwrap();
        id
    }

    fn agent_connection(&self) -> Option<ConnectionView> {
        self.store
            .list_agents(&self.project)
            .unwrap()
            .into_iter()
            .find(|a| a.id == "A-1")
            .unwrap()
            .connection
    }

    fn open(&self) -> board_core::business::store::Connected {
        self.store
            .open_board_connection(&self.project, "A-1", "claude-code", "board run", t0())
            .unwrap()
    }

    fn run(&self, id: i64, secret: &str) {
        self.store
            .set_agent_status_connected(
                &self.project,
                id,
                RunState::Running,
                ctx(Actor::Ai),
                secret,
                t0(),
            )
            .unwrap();
    }
}

fn files_under(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_under(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[test]
fn the_board_opens_a_connection_for_its_session() {
    let fx = fx();
    let connected = fx.open();
    assert_eq!(connected.connection.tool, "claude-code");
    let verified = fx
        .store
        .verify_connection(&fx.project, &connected.secret, t0())
        .unwrap();
    assert_eq!(verified.agent_id.as_deref(), Some("A-1"));
    assert_eq!(fx.agent_connection().unwrap().session_label, "board run");
    // Only the digest is stored: the secret is in no file.
    let mut files = Vec::new();
    files_under(fx.root.path(), &mut files);
    for file in files {
        let bytes = std::fs::read(&file).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            !text.contains(&connected.secret),
            "the secret was written to {file:?}"
        );
    }
}

#[test]
fn an_unknown_agent_gets_no_connection() {
    let fx = fx();
    assert!(matches!(
        fx.store
            .open_board_connection(&fx.project, "A-9", "codex", "board run", t0()),
        Err(CliError::AgentNotFound { .. })
    ));
}

#[test]
fn a_live_connection_does_not_block_the_board_and_is_replaced_with_its_run_paused() {
    let fx = fx();
    let first = fx.open();
    let id = fx.doing_task();
    fx.run(id, &first.secret);
    let second = fx.open();
    assert_ne!(first.secret, second.secret);
    assert!(
        fx.store
            .verify_connection(&fx.project, &first.secret, t0())
            .is_err()
    );
    assert!(
        fx.store
            .verify_connection(&fx.project, &second.secret, t0())
            .is_ok()
    );
    assert_eq!(
        fx.store.task(&fx.project, id).unwrap().agent_status,
        RunState::Paused
    );
}

#[test]
fn revoking_ends_the_secret_pauses_the_run_and_a_new_start_gets_a_fresh_connection() {
    let fx = fx();
    let first = fx.open();
    let id = fx.doing_task();
    fx.run(id, &first.secret);
    let paused = fx
        .store
        .revoke_board_connection(&fx.project, &first.connection.id, t0())
        .unwrap();
    assert_eq!(paused, vec![id]);
    assert!(fx.agent_connection().is_none());
    assert!(
        fx.store
            .verify_connection(&fx.project, &first.secret, t0())
            .is_err()
    );
    // Revoking twice is harmless.
    assert!(
        fx.store
            .revoke_board_connection(&fx.project, &first.connection.id, t0())
            .unwrap()
            .is_empty()
    );
    let next = fx.open();
    assert_ne!(next.connection.id, first.connection.id);
    assert!(
        fx.store
            .verify_connection(&fx.project, &next.secret, t0())
            .is_ok()
    );
}
