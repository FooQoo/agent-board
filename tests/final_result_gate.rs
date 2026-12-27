//! A final result of an AI card with unmet acceptance conditions is refused with
//! `acceptance_unmet`: nothing is saved and the card stays where it is. The agent meets the
//! conditions, or a person changes them, and sends the result again.

use board_core::business::results::ResultInput;
use board_core::business::store::FileStore;
use board_core::domain::{Actor, Assignee, ChangeContext, Column, NewTask, ProjectId, ResultKind};
use board_core::error::CliError;
use chrono::{DateTime, TimeZone, Utc};

const TWO_CONDITIONS: &str = "---\nacceptance:\n  - id: AC-1\n    text: First\n    done: false\n  - id: AC-2\n    text: Second\n    done: false\n---\n\nBody\n";

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap()
}

struct Fx {
    _root: tempfile::TempDir,
    store: FileStore,
    project: ProjectId,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let store = FileStore::open(&root.path().join("shared"));
    let project = store.create_project("Gate", now()).unwrap().id;
    Fx {
        _root: root,
        store,
        project,
    }
}

fn final_input(summary: &str) -> ResultInput {
    ResultInput {
        kind: ResultKind::Final,
        title: None,
        summary: summary.into(),
        link: None,
        images: Vec::new(),
        key: None,
        published: None,
        plan: None,
    }
}

impl Fx {
    fn card(&self, assignee: Assignee) -> i64 {
        self.store
            .create_task(
                &self.project,
                NewTask {
                    title: "Card".into(),
                    description: TWO_CONDITIONS.into(),
                    assignee,
                    actor: Actor::Human,
                    draft: None,
                },
                now(),
            )
            .unwrap()
            .id
    }

    fn check(&self, id: i64, condition: &str) {
        self.store
            .set_acceptance_done(&self.project, id, condition, true, now())
            .unwrap();
    }

    fn refuse(&self, id: i64) -> Vec<String> {
        let error = self
            .store
            .add_result(&self.project, id, final_input("All done."), now())
            .unwrap_err();
        match error {
            CliError::AcceptanceUnmet { id: card, unmet } => {
                assert_eq!(card, id);
                unmet
            }
            other => panic!("expected acceptance_unmet, got {other:?}"),
        }
    }

    fn results(&self, id: i64) -> usize {
        self.store.task(&self.project, id).unwrap().results.len()
    }
}

#[test]
fn a_final_result_with_unmet_conditions_is_refused_and_nothing_is_saved() {
    let f = fx();
    let id = f.card(Assignee::Ai);
    f.check(id, "AC-1");
    assert_eq!(f.refuse(id), ["AC-2"]);
    assert_eq!(f.results(id), 0);
    let task = f.store.task(&f.project, id).unwrap();
    assert_ne!(task.task_status, Column::Done);
}

#[test]
fn the_same_result_is_recorded_once_the_conditions_are_met() {
    let f = fx();
    let id = f.card(Assignee::Ai);
    f.refuse(id);
    f.check(id, "AC-1");
    f.check(id, "AC-2");
    let recorded = f
        .store
        .add_result(&f.project, id, final_input("All done."), now())
        .unwrap();
    assert!(recorded.created);
    assert_eq!(f.results(id), 1);
}

#[test]
fn a_final_result_with_every_condition_met_is_recorded_normally() {
    let f = fx();
    let id = f.card(Assignee::Ai);
    f.check(id, "AC-1");
    f.check(id, "AC-2");
    let recorded = f
        .store
        .add_result(&f.project, id, final_input("All done."), now())
        .unwrap();
    assert!(recorded.created);
}

#[test]
fn progress_results_and_cards_of_a_person_are_not_gated() {
    let f = fx();
    let ai = f.card(Assignee::Ai);
    let mut progress = final_input("A first look.");
    progress.kind = ResultKind::Progress;
    assert!(
        f.store
            .add_result(&f.project, ai, progress, now())
            .unwrap()
            .created
    );
    let human = f.card(Assignee::Human);
    assert!(
        f.store
            .add_result(&f.project, human, final_input("Done by hand."), now())
            .unwrap()
            .created
    );
}

#[test]
fn a_done_card_takes_its_first_late_final_result_without_the_gate() {
    let f = fx();
    let id = f.card(Assignee::Ai);
    f.store
        .move_work_task_for_user(
            &f.project,
            id,
            Column::Done,
            ChangeContext {
                actor: Actor::Human,
                reason: "Done.".into(),
            },
            now(),
        )
        .unwrap();
    let recorded = f
        .store
        .add_result(&f.project, id, final_input("Written late."), now())
        .unwrap();
    assert!(recorded.created);
}
