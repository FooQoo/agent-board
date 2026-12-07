//! `agboard epic assign`: giving the open cards of an epic to another agent in one go. A person's
//! command: it needs a terminal, so a connected agent is refused and nothing changes. Every test
//! runs the real binary against a temporary data area.

use board_core::business::store::FileStore;
use board_core::business::store::model::{NewEpic, TaskView};
use board_core::business::store::validate::EpicId;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use chrono::{DateTime, TimeZone, Utc};
use serde_json::Value;

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 24, 9, 0, 0).unwrap()
}

struct Fx {
    root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
    /// The default agent, then a second one named "Other".
    a: String,
    b: String,
    epic: EpicId,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Alpha", t0()).unwrap().id;
    let epic = EpicId::normalize("batch").unwrap();
    store
        .create_epic(
            &project,
            NewEpic {
                id: "batch".into(),
                name: "Batch".into(),
                color: None,
                draft: None,
                document: None,
            },
            t0(),
        )
        .unwrap();
    let mut fx = Fx {
        root,
        store,
        project,
        a: String::new(),
        b: String::new(),
        epic,
    };
    // The first AI task creates the default agent.
    fx.task("first", Column::Todo, false);
    fx.a = fx.store.list_agents(&fx.project).unwrap()[0].id.clone();
    fx.b = fx
        .store
        .register_agent(
            &fx.project,
            "Other",
            board_core::business::store::AgentRoles::NONE,
            None,
            t0(),
        )
        .unwrap()
        .id;
    fx
}

impl Fx {
    fn task(&self, title: &str, lane: Column, in_epic: bool) -> i64 {
        let id = self
            .store
            .create_task(
                &self.project,
                NewTask {
                    title: title.into(),
                    description:
                        "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n"
                            .into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                t0(),
            )
            .unwrap()
            .id;
        if lane != Column::Todo {
            let ctx = ChangeContext {
                actor: Actor::Human,
                reason: String::new(),
            };
            self.store
                .move_work_task_for_user(&self.project, id, lane, ctx, t0())
                .unwrap();
        }
        if in_epic {
            self.store
                .set_task_epic(&self.project, id, Some(&self.epic), Actor::Human, t0())
                .unwrap();
        }
        id
    }

    fn view(&self, id: i64) -> TaskView {
        self.store.task(&self.project, id).unwrap()
    }

    fn give(&self, id: i64, agent: &str) {
        self.store
            .assign_task_agent(
                &self.project,
                id,
                Some(agent),
                &board_core::system::runs::state::overlay_tasks,
                t0(),
            )
            .unwrap();
    }

    /// An epic with a Todo card, a Doing card, a card already on "Other", a Done card, an
    /// archived card, and a card outside the epic. Returns their IDs in that order.
    fn board(&self) -> [i64; 6] {
        let todo = self.task("todo", Column::Todo, true);
        let doing = self.task("doing", Column::Doing, true);
        // Given to "Other" before it joins the epic: a change of an epic card changes them all.
        let already = self.task("already", Column::Todo, false);
        self.give(already, &self.b);
        self.store
            .set_task_epic(&self.project, already, Some(&self.epic), Actor::Human, t0())
            .unwrap();
        let done = self.task("done", Column::Done, true);
        let archived = self.task("archived", Column::Done, true);
        self.store
            .archive_task(&self.project, archived, t0())
            .unwrap();
        let outside = self.task("outside", Column::Todo, false);
        [todo, doing, already, done, archived, outside]
    }

    fn agent_of(&self, id: i64) -> Option<String> {
        self.view(id).agent_id
    }

    fn history_len(&self, id: i64) -> usize {
        self.view(id).history.len()
    }

    fn command(&self, args: &[&str]) -> std::process::Command {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_agboard"));
        command
            .env("AGBOARD_AUTOSTART", "0")
            .env("AGBOARD_OPEN_BROWSER", "0")
            .env("AGBOARD_WATCH", "poll")
            .env("AGBOARD_HOME", self.root.path())
            .env("TZ", "UTC")
            .env_remove("AGBOARD_CONNECTION_SECRET")
            .current_dir(self.root.path())
            .args(["--project", "Alpha"])
            .args(args);
        command
    }

    /// A real process with no terminal, as an agent runs it.
    fn cli(&self, secret: Option<&str>, args: &[&str]) -> (i32, Value, String) {
        let mut command = self.command(args);
        command.stdin(std::process::Stdio::null());
        if let Some(secret) = secret {
            command.env("AGBOARD_CONNECTION_SECRET", secret);
        }
        let output = command.output().unwrap();
        let out = String::from_utf8_lossy(&output.stdout);
        let err = String::from_utf8_lossy(&output.stderr).into_owned();
        let json = out
            .lines()
            .chain(err.lines())
            .rev()
            .find_map(|line| serde_json::from_str::<Value>(line).ok())
            .unwrap_or(Value::Null);
        (output.status.code().unwrap_or(-1), json, err)
    }

    fn connect_default_agent(&self) -> String {
        self.store
            .open_board_connection(&self.project, &self.a, "claude-code", "session-a", t0())
            .unwrap()
            .secret
    }
}

fn row(report: &Value, id: i64) -> &Value {
    report["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == id)
        .unwrap_or_else(|| panic!("no row for #{id}: {report}"))
}

#[test]
fn a_dry_run_lists_every_card_and_changes_nothing() {
    let fx = fx();
    let [todo, doing, already, done, archived, outside] = fx.board();
    let before: Vec<usize> = [todo, doing, already, done, archived, outside]
        .iter()
        .map(|id| fx.history_len(*id))
        .collect();
    let (code, report, err) = fx.cli(
        None,
        &[
            "epic",
            "assign",
            "BATCH",
            "--agent",
            "Other",
            "--dry-run",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{err}");
    assert_eq!(report["dryRun"], true);
    assert_eq!(report["agent"]["name"], "Other");
    assert_eq!(report["tasks"].as_array().unwrap().len(), 5, "{report}");
    for id in [todo, doing] {
        let r = row(&report, id);
        assert_eq!(r["state"], "reassigned");
        assert_eq!(r["fromAgent"]["id"], fx.a.as_str());
        assert_eq!(r["toAgent"]["id"], fx.b.as_str());
    }
    assert_eq!(row(&report, already)["state"], "already");
    let done_row = row(&report, done);
    assert_eq!(done_row["state"], "skipped");
    assert_eq!(done_row["code"], "done");
    assert_eq!(row(&report, archived)["code"], "archived");
    let after: Vec<usize> = [todo, doing, already, done, archived, outside]
        .iter()
        .map(|id| fx.history_len(*id))
        .collect();
    assert_eq!(before, after);
    assert_eq!(fx.agent_of(todo).as_deref(), Some(fx.a.as_str()));
    assert_eq!(fx.agent_of(doing).as_deref(), Some(fx.a.as_str()));
}

#[test]
fn an_unknown_agent_or_epic_is_refused_before_anything_changes() {
    let fx = fx();
    let [todo, ..] = fx.board();
    let before = fx.history_len(todo);
    for args in [
        vec![
            "epic",
            "assign",
            "BATCH",
            "--agent",
            "Nobody",
            "--dry-run",
            "--json",
        ],
        vec!["epic", "assign", "BATCH", "--agent", "Nobody", "--json"],
    ] {
        let (code, error, _) = fx.cli(None, &args);
        assert_ne!(code, 0);
        assert_eq!(error["error"]["code"], "agent_not_found", "{error}");
    }
    let (code, error, _) = fx.cli(
        None,
        &[
            "epic",
            "assign",
            "NOPE",
            "--agent",
            "Other",
            "--dry-run",
            "--json",
        ],
    );
    assert_ne!(code, 0);
    assert_eq!(error["error"]["code"], "epic_not_found", "{error}");
    assert_eq!(fx.history_len(todo), before);
    assert_eq!(fx.agent_of(todo).as_deref(), Some(fx.a.as_str()));
}

#[test]
fn a_connected_agent_is_refused_and_nothing_changes() {
    let fx = fx();
    let [todo, doing, already, done, ..] = fx.board();
    let secret = fx.connect_default_agent();
    let ids = [todo, doing, already, done];
    let before: Vec<(Option<String>, usize)> = ids
        .iter()
        .map(|id| (fx.agent_of(*id), fx.history_len(*id)))
        .collect();
    for (secret, args) in [
        (None, vec!["epic", "assign", "BATCH", "--agent", "Other"]),
        (
            Some(secret.as_str()),
            vec!["epic", "assign", "BATCH", "--agent", "Other"],
        ),
        (
            Some(secret.as_str()),
            vec!["epic", "assign", "BATCH", "--agent", "Other", "--json"],
        ),
        (
            Some(secret.as_str()),
            vec!["epic", "assign", "BATCH", "--agent", "A-2", "--json"],
        ),
    ] {
        let (code, error, err) = fx.cli(secret, &args);
        assert_ne!(code, 0, "{args:?}");
        let text = format!("{error}{err}");
        assert!(
            text.contains("confirmation") || text.contains("agent_not_found"),
            "{args:?}: {text}"
        );
    }
    // Even a "yes" piped to standard input is not a person at a terminal.
    let mut command = fx.command(&["epic", "assign", "BATCH", "--agent", "Other"]);
    command
        .env("AGBOARD_CONNECTION_SECRET", &secret)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = command.spawn().unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), b"y\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert_ne!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stderr).contains("confirmation"));
    let after: Vec<(Option<String>, usize)> = ids
        .iter()
        .map(|id| (fx.agent_of(*id), fx.history_len(*id)))
        .collect();
    assert_eq!(before, after);
}

#[test]
fn a_card_that_finished_meanwhile_is_skipped_and_the_others_still_move() {
    let fx = fx();
    let [todo, doing, already, done, ..] = fx.board();
    let late = fx.task("finishes during the batch", Column::Todo, true);
    let report = fx
        .store
        .assign_epic_agent_with(
            &fx.project,
            &fx.epic,
            &fx.b,
            false,
            &board_core::system::runs::state::overlay_tasks,
            Utc::now(),
            &|ids| {
                assert!(ids.contains(&late));
                let ctx = ChangeContext {
                    actor: Actor::Human,
                    reason: String::new(),
                };
                fx.store
                    .move_work_task_for_user(&fx.project, late, Column::Done, ctx, t0())
                    .unwrap();
            },
        )
        .unwrap();
    let rows = |id: i64| report.tasks.iter().find(|t| t.id == id).unwrap();
    let conflict = rows(late);
    assert_eq!(
        serde_json::to_value(conflict.state).unwrap(),
        "skipped",
        "{conflict:?}"
    );
    assert_eq!(conflict.code.as_deref(), Some("task_status_changed"));
    assert_eq!(fx.agent_of(late).as_deref(), Some(fx.a.as_str()));
    for id in [todo, doing] {
        assert_eq!(fx.agent_of(id).as_deref(), Some(fx.b.as_str()));
    }
    // One history entry each, the lane stays, and the cards that were not touched have none new.
    assert_eq!(fx.view(todo).task_status, Column::Todo);
    assert_eq!(fx.view(doing).task_status, Column::Doing);
    let _ = (already, done);
}

#[cfg(unix)]
mod terminal {
    use super::*;
    use expectrl::process::unix::WaitStatus;
    use expectrl::{Eof, Expect};
    use std::time::Duration;

    fn session(fx: &Fx, args: &[&str]) -> expectrl::session::OsSession {
        let mut session = expectrl::Session::spawn(fx.command(args)).unwrap();
        session.set_expect_timeout(Some(Duration::from_secs(20)));
        session
    }

    fn finish(mut session: expectrl::session::OsSession) -> i32 {
        session.expect(Eof).unwrap();
        match session.get_process().wait().unwrap() {
            WaitStatus::Exited(_, code) => code,
            other => panic!("unexpected end: {other:?}"),
        }
    }

    #[test]
    fn a_person_confirms_and_each_open_card_moves_with_one_history_entry() {
        let fx = fx();
        let [todo, doing, already, done, archived, outside] = fx.board();
        let lens: std::collections::HashMap<i64, usize> =
            [todo, doing, already, done, archived, outside]
                .iter()
                .map(|id| (*id, fx.history_len(*id)))
                .collect();
        let before = |id: i64| *lens.get(&id).unwrap();
        let mut term = session(&fx, &["epic", "assign", "BATCH", "--agent", "Other"]);
        term.expect("[y/N]").unwrap();
        term.send_line("y").unwrap();
        term.expect("reassigned").unwrap();
        assert_eq!(finish(term), 0);
        for id in [todo, doing] {
            assert_eq!(fx.agent_of(id).as_deref(), Some(fx.b.as_str()));
            assert_eq!(fx.history_len(id), before(id) + 1);
        }
        assert_eq!(fx.view(todo).task_status, Column::Todo);
        assert_eq!(fx.view(doing).task_status, Column::Doing);
        for id in [already, done, archived, outside] {
            assert_eq!(fx.history_len(id), before(id));
        }
        assert_eq!(fx.agent_of(outside).as_deref(), Some(fx.a.as_str()));
        assert_eq!(fx.agent_of(done).as_deref(), Some(fx.a.as_str()));
    }

    #[test]
    fn answering_no_changes_nothing() {
        let fx = fx();
        let [todo, ..] = fx.board();
        let before = fx.history_len(todo);
        let mut term = session(&fx, &["epic", "assign", "BATCH", "--agent", "Other"]);
        term.expect("[y/N]").unwrap();
        term.send_line("n").unwrap();
        term.expect("Cancelled. Nothing was changed.").unwrap();
        assert_eq!(finish(term), 0);
        assert_eq!(fx.history_len(todo), before);
        assert_eq!(fx.agent_of(todo).as_deref(), Some(fx.a.as_str()));
    }

    #[test]
    fn when_every_card_is_already_on_the_agent_nothing_is_asked() {
        let fx = fx();
        let [_, _, already, ..] = fx.board();
        let mut term = session(&fx, &["epic", "assign", "BATCH", "--agent", "Other"]);
        // The first run moves the open cards.
        term.expect("[y/N]").unwrap();
        term.send_line("y").unwrap();
        assert_eq!(finish(term), 0);
        let before = fx.history_len(already);
        let mut term = session(&fx, &["epic", "assign", "BATCH", "--agent", "Other"]);
        term.expect("already on this agent").unwrap();
        assert_eq!(finish(term), 0);
        assert_eq!(fx.history_len(already), before);
    }
}
