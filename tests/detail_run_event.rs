//! The `run` event of a task's Detail stream carries what the card's run button needs: whether the
//! assigned agent has a tool, the card's run, and its epic's run. Each part is the answer of the
//! route that serves it on its own, so the two cannot disagree. Servers listen on port 0 in a
//! temporary data directory.

mod common;

use board_core::business::store::model::NewEpic;
use board_core::business::store::validate::EpicId;
use board_core::business::store::{AgentRoles, FileStore};
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId};
use board_core::server::contracts::{DetailEvent, StreamValidator};
use chrono::Utc;
use common::Running;
use serde_json::Value;
use std::cell::OnceCell;

struct Board {
    home: tempfile::TempDir,
    server: OnceCell<Running>,
    project: ProjectId,
    store: FileStore,
}

impl Board {
    fn start() -> Board {
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        Board {
            home,
            server: OnceCell::new(),
            project,
            store,
        }
    }

    /// The server starts at the first read, so it sees every card made before.
    fn server(&self) -> &Running {
        self.server.get_or_init(|| Running::start(self.home.path()))
    }

    fn card(&self, assignee: Assignee, column: Column, tool: Option<&str>) -> i64 {
        let id = self
            .store
            .create_task(
                &self.project,
                NewTask {
                    title: "Work".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\ndo it".into(),
                    assignee,
                    actor: Actor::Human,
                    draft: None,
                },
                Utc::now(),
            )
            .unwrap()
            .id;
        if assignee == Assignee::Ai {
            let agent = self
                .store
                .register_agent(&self.project, "Runner", AgentRoles::BOTH, tool, Utc::now())
                .unwrap()
                .id;
            self.store
                .assign_task_agent(
                    &self.project,
                    id,
                    Some(&agent),
                    &board_core::system::runs::state::overlay_tasks,
                    Utc::now(),
                )
                .unwrap();
        }
        if column != Column::Todo {
            self.store
                .move_work_task_for_user(
                    &self.project,
                    id,
                    column,
                    ChangeContext {
                        actor: Actor::Human,
                        reason: String::new(),
                    },
                    Utc::now(),
                )
                .unwrap();
        }
        id
    }

    fn detail(&self, card: i64) -> Vec<DetailEvent> {
        let reply = self.server().get(&format!(
            "/api/projects/{}/tasks/{card}/detail",
            self.project
        ));
        assert_eq!(reply.status, 200, "{}", reply.body);
        let events: Vec<DetailEvent> = reply
            .body
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let mut checker = StreamValidator::new();
        for event in &events {
            checker.accept(event).unwrap();
        }
        checker.finish().unwrap();
        events
    }

    fn run_events(&self, card: i64) -> Vec<DetailEvent> {
        self.detail(card)
            .into_iter()
            .filter(|event| matches!(event, DetailEvent::Run { .. }))
            .collect()
    }
}

#[test]
fn a_card_that_can_run_carries_the_answer_of_its_run_route() {
    let board = Board::start();
    let card = board.card(Assignee::Ai, Column::Todo, Some("claude-code"));
    let events = board.detail(card);
    // Right after the attachments, before the first block.
    assert!(matches!(events[2], DetailEvent::Attachments { .. }));
    let DetailEvent::Run {
        has_tool,
        run,
        epic_run,
    } = &events[3]
    else {
        panic!("{:?}", events[3]);
    };
    assert!(*has_tool);
    assert!(epic_run.is_none(), "a card outside an epic has no epic run");
    let route = board
        .server()
        .get(&format!("/api/projects/{}/tasks/{card}/run", board.project))
        .json();
    assert_eq!(*run, route);
    assert_eq!(run["state"], "none");
}

#[test]
fn an_agent_without_a_tool_is_reported() {
    let board = Board::start();
    let card = board.card(Assignee::Ai, Column::Todo, None);
    let events = board.run_events(card);
    let [DetailEvent::Run { has_tool, .. }] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert!(!has_tool);
}

#[test]
fn a_card_that_shows_no_run_button_carries_no_run_event() {
    let board = Board::start();
    let backlog = board.card(Assignee::Ai, Column::Backlog, Some("claude-code"));
    let person = board.card(Assignee::Human, Column::Todo, None);
    assert!(board.run_events(backlog).is_empty());
    assert!(board.run_events(person).is_empty());
    // The history alone has no document, so no run.
    let reply = board.server().get(&format!(
        "/api/projects/{}/tasks/{backlog}/detail?sections=history",
        board.project
    ));
    assert!(!reply.body.contains("\"type\":\"run\""));
}

#[test]
fn the_run_event_follows_the_epics_run_route() {
    let board = Board::start();
    let card = board.card(Assignee::Ai, Column::Todo, Some("claude-code"));
    let epic = EpicId::normalize("RUN").unwrap();
    board
        .store
        .create_epic(
            &board.project,
            NewEpic {
                id: "RUN".into(),
                name: "Run it".into(),
                color: None,
                draft: None,
                document: Some("Goal: ship it.\n".into()),
            },
            Utc::now(),
        )
        .unwrap();
    board
        .store
        .set_task_epic(&board.project, card, Some(&epic), Actor::Human, Utc::now())
        .unwrap();
    let events = board.run_events(card);
    let [DetailEvent::Run { epic_run, .. }] = events.as_slice() else {
        panic!("{events:?}");
    };
    let route: Value = board
        .server()
        .get(&format!("/api/projects/{}/epics/{epic}/run", board.project))
        .json();
    assert_eq!(epic_run.as_ref(), Some(&route));
    assert_eq!(route["hasRun"], false);
}

#[test]
fn the_stream_checker_allows_one_run_event_before_the_first_block_of_a_task() {
    use board_core::server::contracts::detail::{
        BlockKind, DetailResource, ResourceId, Section, Versions,
    };
    let run = || DetailEvent::Run {
        has_tool: true,
        run: serde_json::json!({ "state": "none" }),
        epic_run: None,
    };
    let block = DetailEvent::Block {
        kind: BlockKind::Markdown,
        text: "x".into(),
        images: Vec::new(),
    };
    let feed = |resource: DetailResource, id: ResourceId, middle: Vec<DetailEvent>| {
        let versions = Versions {
            document: Some("v".into()),
            history: None,
        };
        let mut events = vec![
            DetailEvent::Start {
                resource,
                id,
                project_id: "p".into(),
                sections: vec![Section::Document],
                versions,
            },
            DetailEvent::SectionStart {
                section: Section::Document,
            },
        ];
        events.extend(middle);
        let mut checker = StreamValidator::new();
        events.iter().try_for_each(|event| checker.accept(event))
    };
    let task = |middle| feed(DetailResource::Task, ResourceId::Task(1), middle);
    assert!(task(vec![run(), block.clone()]).is_ok());
    assert!(task(vec![run(), run()]).is_err(), "twice");
    assert!(task(vec![block.clone(), run()]).is_err(), "after a block");
    assert!(
        feed(
            DetailResource::Epic,
            ResourceId::Epic("E".into()),
            vec![run()]
        )
        .is_err(),
        "an epic has no run"
    );
}
