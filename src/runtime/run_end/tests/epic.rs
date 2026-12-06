//! How the run of an epic ends, from its cards.

use super::*;
use crate::business::store::model::NewEpic;
use crate::business::store::validate::EpicId;
use crate::runtime::run_end::run_end_of;

impl Fx {
    /// The card in a new epic, and the key of the epic's run.
    fn epic_run(&self) -> (EpicId, i64) {
        let epic = EpicId::normalize("RUN").unwrap();
        self.files
            .create_epic(
                &self.project,
                NewEpic {
                    id: "RUN".into(),
                    name: "Run it".into(),
                    color: None,
                    draft: None,
                    document: None,
                },
                t0(),
            )
            .unwrap();
        self.files
            .set_task_epic(&self.project, self.task, Some(&epic), Actor::Human, t0())
            .unwrap();
        let key = self
            .host
            .store
            .epic_run_key(self.project.as_str(), epic.as_str(), 1)
            .unwrap();
        (epic, key)
    }

    fn move_card(&self, to: Column) {
        let ctx = ChangeContext {
            actor: Actor::Human,
            reason: String::new(),
        };
        self.files
            .move_work_task_for_user(&self.project, self.task, to, ctx, t0())
            .unwrap();
    }

    fn epic_end(&self, key: i64) -> Option<RunEnd> {
        run_end_of(&self.files, &self.host.store, self.project.as_str(), key)
    }
}

#[test]
fn an_epics_run_goes_on_while_a_card_of_the_run_is_left() {
    let fx = fx();
    let (_, key) = fx.epic_run();
    assert_eq!(fx.epic_end(key), None);
    fx.move_card(Column::Done);
    assert_eq!(fx.epic_end(key), Some(RunEnd::Finished));
}

#[test]
fn an_epic_left_with_no_card_of_the_run_ends_its_run() {
    let fx = fx();
    let (_, key) = fx.epic_run();
    // Every card back in the Backlog: no card is the run's to do any more.
    fx.move_card(Column::Backlog);
    assert_eq!(fx.epic_end(key), Some(RunEnd::Finished));
    // Sent again, it is the run's again.
    fx.move_card(Column::Todo);
    assert_eq!(fx.epic_end(key), None);
    // Taken out of the epic, the card leaves the epic with nothing.
    fx.files
        .set_task_epic(&fx.project, fx.task, None, Actor::Human, t0())
        .unwrap();
    assert_eq!(fx.epic_end(key), Some(RunEnd::Finished));
}

#[test]
fn a_deleted_epic_ends_its_run_as_deleted() {
    let fx = fx();
    let (epic, key) = fx.epic_run();
    fx.files
        .set_task_epic(&fx.project, fx.task, None, Actor::Human, t0())
        .unwrap();
    fx.files.delete_epic(&fx.project, &epic).unwrap();
    assert_eq!(fx.epic_end(key), Some(RunEnd::Deleted));
}
