//! Builders shared by the nudge tests.

use super::{Call, Facts, Lang, Turn};
use crate::domain::{Actor, Assignee, Column, NewTask, RunState};
use crate::business::store::FileStore;
use crate::business::progress::{self, FinalResultMissing, Include, Progress};

pub fn call(command: &str) -> Call {
    Call {
        name: "Bash".into(),
        command: command.into(),
        path: String::new(),
    }
}

pub fn write_call(path: &str) -> Call {
    Call {
        name: "Write".into(),
        command: String::new(),
        path: path.into(),
    }
}

/// A progress table with one AI task, running in Doing when `running`, and the
/// given ids listed as missing a final result.
pub fn progress_with(running: bool, missing: &[i64]) -> Progress {
    let home = tempfile::tempdir().unwrap();
    let store = FileStore::open(&home.path().join("shared"));
    let now = chrono::Utc::now();
    let project = store.create_project("Demo", now).unwrap().id;
    store
        .create_task(
            &project,
            NewTask {
                title: "T".into(),
                description: "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\n## 作業内容\n\nx\n".into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            now,
        )
        .unwrap();
    let snapshot = store.board(&project).unwrap();
    let mut table = progress::build_with(&snapshot, store.shared_dir(), now, Include::default());
    for task in table
        .epics
        .iter_mut()
        .flat_map(|e| e.tasks.iter_mut())
        .chain(table.unassigned.iter_mut())
    {
        task.draft = None;
        if running {
            task.task_status = Column::Doing;
            task.agent_status = RunState::Running;
        }
    }
    // The one task is not picked up next unless a case says so.
    table.next_tasks.clear();
    table.final_result_missing = missing
        .iter()
        .map(|id| FinalResultMissing {
            id: *id,
            title: "T".into(),
            task_path: "p".into(),
        })
        .collect();
    table
}

/// Everything a rule can see, owned, so a case can be written as a value.
#[derive(Default)]
pub struct Scenario {
    pub message: Option<&'static str>,
    pub turn: Option<Turn>,
    pub progress: Option<Progress>,
    /// The facts come from a session the board launched for a card.
    pub board_session: bool,
    /// The facts come from the planning session the board launched for a request.
    pub planning_session: bool,
    /// The facts come from a chat the user approved as an orchestrator.
    pub orchestrator_session: bool,
}

impl Scenario {
    /// A turn that made `calls`, ended with `message`, over `progress`.
    pub fn turn(message: &'static str, calls: Vec<Call>, progress: Option<Progress>) -> Scenario {
        Scenario {
            message: Some(message),
            turn: Some(Turn {
                last_text: None,
                calls,
            }),
            progress,
            board_session: false,
            planning_session: false,
            orchestrator_session: false,
        }
    }

    /// The same scenario, seen from a chat the user approved as an orchestrator.
    pub fn in_orchestrator_session(self) -> Scenario {
        Scenario {
            orchestrator_session: true,
            ..self
        }
    }

    /// The same scenario, seen from a session the board launched for a card.
    pub fn in_board_session(self) -> Scenario {
        Scenario {
            board_session: true,
            ..self
        }
    }

    /// The same scenario, seen from the planning session the board launched for a request.
    pub fn in_planning_session(self) -> Scenario {
        Scenario {
            board_session: true,
            planning_session: true,
            ..self
        }
    }

    /// Only a progress table: what a `State` rule sees.
    pub fn state(progress: Progress) -> Scenario {
        Scenario {
            progress: Some(progress),
            ..Scenario::default()
        }
    }

    pub fn facts(&self) -> Facts<'_> {
        Facts {
            progress: self.progress.as_ref(),
            turn: self.turn.as_ref(),
            message: self.message,
            now: chrono::Utc::now(),
            lang: Lang::from_locale(self.progress.as_ref().and_then(|p| p.locale.as_deref())),
            board_session: self.board_session,
            planning_session: self.planning_session,
            orchestrator_session: self.orchestrator_session,
        }
    }
}
