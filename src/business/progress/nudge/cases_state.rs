//! Cases of the state rules over conditions, epics, and the next task.

use super::cases::{Case, case};
use super::test_support::{Scenario, progress_with};
use crate::business::progress::{EpicToClose, Progress, ProgressTask};
use crate::domain::Column;

/// The table's only task, for a case to change.
pub(super) fn task(p: &mut Progress) -> &mut ProgressTask {
    p.epics
        .iter_mut()
        .flat_map(|e| e.tasks.iter_mut())
        .chain(p.unassigned.iter_mut())
        .next()
        .unwrap()
}

pub(super) fn with(change: impl FnOnce(&mut Progress)) -> Scenario {
    let mut p = progress_with(false, &[]);
    change(&mut p);
    Scenario::state(p)
}

pub(super) fn doing(p: &mut Progress) {
    task(p).task_status = Column::Doing;
}

fn final_with(done: usize, has_final: bool) -> Scenario {
    with(|p| {
        doing(p);
        let t = task(p);
        t.has_final_result = has_final;
        t.acceptance.done = done;
        t.acceptance.total = 2;
    })
}

fn epic(path: &str) -> EpicToClose {
    EpicToClose {
        id: "E1".into(),
        name: "E".into(),
        document_path: path.into(),
    }
}

pub fn all() -> Vec<Case> {
    vec![
        case(
            "conditions",
            "a final result and conditions left",
            true,
            final_with(1, true),
        ),
        case(
            "conditions",
            "all conditions done",
            false,
            final_with(2, true),
        ),
        case(
            "conditions",
            "no final result yet",
            false,
            final_with(0, false),
        ),
        case(
            "epic-close",
            "all tasks done with an unchecked condition",
            true,
            with(|p| p.epics_to_close.push(epic("/tmp/EPIC.md"))),
        ),
        case("epic-close", "no epic to close", false, with(|_| {})),
        case(
            "next-task",
            "a next task and nothing in Doing",
            true,
            with(|p| {
                let id = task(p).id;
                p.next_tasks.push(crate::business::progress::NextTask {
                    id,
                    title: "T".into(),
                    epic_id: None,
                    task_path: "p".into(),
                    why: crate::business::progress::NextReason::NextInEpic,
                });
            }),
        ),
        case("next-task", "no next task", false, with(|_| {})),
        case(
            "next-task",
            "an AI task is in Doing",
            false,
            with(|p| {
                doing(p);
                let id = task(p).id;
                p.next_tasks.push(crate::business::progress::NextTask {
                    id,
                    title: "T".into(),
                    epic_id: None,
                    task_path: "p".into(),
                    why: crate::business::progress::NextReason::Resume,
                });
            }),
        ),
    ]
}
