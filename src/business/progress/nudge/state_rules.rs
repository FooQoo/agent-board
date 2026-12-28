//! State rules about conditions, epics, lanes, and the next task. Each reads only the progress
//! table and the clock.

use chrono::Duration;

use super::{Facts, Finding, Lang};
use crate::business::progress::{Progress, ProgressTask};
use crate::domain::{Assignee, Column};

/// No task has changed lane for this long: the Doing lane is due for a review.
pub const LANE_REVIEW_MINUTES: i64 = 30;

fn tasks(progress: &Progress) -> impl Iterator<Item = &ProgressTask> {
    progress
        .epics
        .iter()
        .flat_map(|e| e.tasks.iter())
        .chain(progress.unassigned.iter())
}

fn ai_tasks(progress: &Progress) -> impl Iterator<Item = &ProgressTask> {
    tasks(progress).filter(|t| t.assignee == Assignee::Ai)
}

/// A task in Doing has a final result but not every condition is done.
pub fn conditions(facts: &Facts) -> Vec<Finding> {
    let Some(progress) = facts.progress else {
        return Vec::new();
    };
    ai_tasks(progress)
        .filter(|t| {
            t.draft.is_none()
                && t.task_status == Column::Doing
                && t.has_final_result
                && !t.acceptance_error
                && t.acceptance.done < t.acceptance.total
        })
        .map(|t| {
            Finding::new(match facts.lang {
                Lang::En => format!(
                    "Task #{id} has a final result but {done} of {total} acceptance conditions are done: record the verification and set the conditions done in its TASK.md.",
                    id = t.id,
                    done = t.acceptance.done,
                    total = t.acceptance.total
                ),
                Lang::Ja => format!(
                    "タスク #{id} は最終成果がありますが、受け入れ条件は {total} 件中 {done} 件しか完了していません。検証内容を記録し、TASK.md の条件を完了にしてください。",
                    id = t.id,
                    done = t.acceptance.done,
                    total = t.acceptance.total
                ),
            })
            .task(t.id)
        })
        .collect()
}

/// An epic has every task Done and an unchecked reference condition.
pub fn epic_close(facts: &Facts) -> Vec<Finding> {
    let Some(progress) = facts.progress else {
        return Vec::new();
    };
    progress
        .epics_to_close
        .iter()
        .map(|e| {
            Finding::new(match facts.lang {
                Lang::En => format!(
                    "Epic {id} has every task Done but unchecked reference conditions in its EPIC.md ({path}): verify them and record the outcome.",
                    id = e.id,
                    path = e.document_path.display()
                ),
                Lang::Ja => format!(
                    "エピック {id} はすべてのタスクが Done ですが、EPIC.md({path})に未チェックの参照条件が残っています。確認して、結果を記録してください。",
                    id = e.id,
                    path = e.document_path.display()
                ),
            })
            .epic(e.id.clone())
        })
        .collect()
}

/// No card has moved between lanes for a while, and Doing or Todo holds a card to review: any
/// card in Doing, and an AI card in Todo. Backlog never counts. A card with a history entry later
/// than the last lane move counts as reviewed and is left out until the next lane move.
pub fn lane_review(facts: &Facts) -> Vec<Finding> {
    let Some(progress) = facts.progress else {
        return Vec::new();
    };
    let Some(last_move) = progress.last_lane_move_at else {
        return Vec::new();
    };
    if facts.now - last_move <= Duration::minutes(LANE_REVIEW_MINUTES) {
        return Vec::new();
    }
    let ids = |keep: &dyn Fn(&ProgressTask) -> bool| -> String {
        let mut ids: Vec<i64> = tasks(progress)
            .filter(|t| {
                t.draft.is_none() && t.last_history_at.is_none_or(|at| at <= last_move) && keep(t)
            })
            .map(|t| t.id)
            .collect();
        ids.sort_unstable();
        ids.iter()
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let parked = ids(&|t| t.task_status == Column::Doing);
    let queued = ids(&|t| t.task_status == Column::Todo && t.assignee == Assignee::Ai);
    if parked.is_empty() && queued.is_empty() {
        return Vec::new();
    }
    let ja = facts.lang == Lang::Ja;
    let mut text = if ja {
        format!(
            "{LANE_REVIEW_MINUTES} 分間、どのカードもレーン間を移動していません。ボードを見直してください。"
        )
    } else {
        format!(
            "No card has moved between lanes for {LANE_REVIEW_MINUTES} minutes. Review the board."
        )
    };
    if !parked.is_empty() {
        text.push_str(&if ja {
            format!(
                " Doing に、最後の移動から記録のないカードがあります: {parked}。続けられるものは再開してください。順番待ちのカード(たとえばリリース待ち)は、Todo に戻してよいか本人に確認してください(エージェントは Doing から Todo へ移せません)。完了条件を満たしているカードは、完了を確認してください。"
            )
        } else {
            format!(
                " Doing holds cards with nothing recorded since the last move: {parked}. Resume the ones that can continue; for a card that is waiting its turn (for example, for a release), ask the person whether to send it back to Todo (an agent cannot move Doing to Todo); for a card whose completion conditions are met, confirm its completion."
            )
        });
    }
    if !queued.is_empty() {
        text.push_str(&if ja {
            format!(
                " Todo に AI のカードがあります: {queued}。準備ができているものは、作業ループとエピックの順序に従って着手してください。順番待ちのカード(たとえばリリース待ち)は Todo に残し、理由がまだ記録されていなければ `agboard history add` で記録してください。"
            )
        } else {
            format!(
                " Todo holds AI cards: {queued}. Start the ones that are ready, following the work loop and the epic order; a card that is waiting its turn (for example, for a release) stays in Todo, with the reason recorded by `agboard history add` if it is not recorded yet."
            )
        });
    }
    text.push_str(facts.lang.pick(
        " Recording the decision with `agboard history add` keeps a card out of this reminder until the next lane move.",
        " 判断を `agboard history add` で記録すると、次にレーン間の移動があるまで、そのカードはこの通知に出なくなります。",
    ));
    vec![Finding::new(text)]
}

/// There is a next task and no AI task is in Doing.
pub fn next_task(facts: &Facts) -> Vec<Finding> {
    let Some(progress) = facts.progress else {
        return Vec::new();
    };
    let in_doing = ai_tasks(progress).any(|t| t.draft.is_none() && t.task_status == Column::Doing);
    let Some(next) = progress.next_tasks.first().filter(|_| !in_doing) else {
        return Vec::new();
    };
    vec![
        Finding::new(match facts.lang {
            Lang::En => format!(
                "No AI task is in Doing and task #{id} is next: pick it up (read its epic and `TASK.md`, then `mv <id> doing --actor ai`; a plan in the Backlog is never next).",
                id = next.id
            ),
            Lang::Ja => format!(
                "Doing に AI タスクがなく、次はタスク #{id} です。着手してください(エピックと `TASK.md` を読み、`mv <id> doing --actor ai` を実行します。Backlog の計画が次になることはありません)。",
                id = next.id
            ),
        })
        .task(next.id),
    ]
}
