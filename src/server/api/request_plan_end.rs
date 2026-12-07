//! The end of a request's planning run: once the planning session has ended, the board records
//! the outcome on the request (the cards the plan made, or why it made none), so the request
//! keeps showing what became of it in the Messages list.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use super::request_plan_detail::{CreatedByPlan, created_during};
use crate::business::decisions::record::{
    MessageView, Plan, PlanFailure, PlanState, QuestionStatus, QuestionView, RequestStatus,
    RequestView,
};
use crate::business::store::FileStore;
use crate::clock;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::server::store::{refresh_index, with_files};
use crate::system::runs::EndedPlanRun;

/// How far back the sweep looks for planning runs that ended: a request whose end was not
/// recorded for longer than this (the server was off) keeps showing it as planning.
const LOOK_BACK_SECONDS: i64 = 7 * 24 * 3600;

/// The plan as it turned out, from the run's end and what the board holds now. `asking` says
/// whether a question the session asked for the request is still open: a session that made no
/// card and left one waits for the answer rather than failing, unless a person stopped it.
fn outcome(
    run: &EndedPlanRun,
    created: &CreatedByPlan,
    asking: bool,
    ended: chrono::DateTime<chrono::Utc>,
) -> Plan {
    let cards: Vec<i64> = created.tasks.iter().map(|task| task.id).collect();
    let epic_id = created.epics.first().map(|epic| epic.id.clone());
    let made = !cards.is_empty() || epic_id.is_some();
    let (state, failure) = if run.stopped || run.ended_at.is_none() {
        (PlanState::Failed, Some(PlanFailure::Stopped))
    } else if !made && asking {
        (PlanState::Awaiting, None)
    } else if run.exit_code != Some(0) {
        (PlanState::Failed, Some(PlanFailure::Error))
    } else if !made {
        (PlanState::Failed, Some(PlanFailure::Empty))
    } else {
        (PlanState::Done, None)
    };
    Plan {
        state,
        ended_at: Some(ended),
        cards,
        epic_id,
        failure,
    }
}

/// The questions the planning session of request `id` asked that still wait for a person: a
/// decision that is neither answered nor withdrawn (one held in sleep mode included), in ID
/// order.
pub(super) fn open_questions_of(questions: &[QuestionView], id: &str) -> Vec<String> {
    let mut open: Vec<&QuestionView> = questions
        .iter()
        .filter(|q| q.request_id.as_deref() == Some(id) && !q.notice)
        .filter(|q| matches!(q.status, QuestionStatus::Open | QuestionStatus::Held))
        .collect();
    open.sort_by_key(|q| q.number());
    open.into_iter().map(|q| q.id.clone()).collect()
}

/// Gives the cards a plan made to the agent the request chose. A request that chose no agent
/// leaves them with the agent they were made with. Done cards and cards a person took are left
/// alone, and a card that cannot change keeps its agent: the plan's outcome is still recorded.
pub(super) fn assign_plan_cards(
    files: &FileStore,
    project: &ProjectId,
    request: &RequestView,
    cards: impl IntoIterator<Item = i64>,
) {
    let Some(agent) = request.agent_id.as_deref() else {
        return;
    };
    for id in cards {
        let _ = files.assign_task_agent(
            project,
            id,
            Some(agent),
            &crate::system::runs::state::overlay_tasks,
            clock::now(),
        );
    }
}

/// Records the end of one run on its request. Returns whether the run is dealt with; `false`
/// means it is looked at again at the next sweep.
async fn record(state: &Arc<AppState>, run: &EndedPlanRun) -> bool {
    let Ok(project) = run.project_id.parse::<ProjectId>() else {
        return true;
    };
    let Ok(Some(plan_run)) = state
        .runtime
        .store
        .request_plan_run(&run.project_id, &run.request_id)
    else {
        return false;
    };
    // A run the request has continued since is no longer what the request shows.
    if plan_run.work_id != run.work_id {
        return true;
    }
    let ended = run
        .ended_at
        .and_then(|at| chrono::DateTime::from_timestamp(at, 0))
        .unwrap_or_else(clock::now);
    let (id, run) = (run.request_id.clone(), run.clone());
    let result = with_files(state, move |files| {
        let MessageView::Request(request) = files.message(&project, &id)? else {
            return Ok(false);
        };
        if request.status != RequestStatus::Accepted
            || request
                .plan
                .as_ref()
                .is_none_or(|plan| plan.state != PlanState::Planning)
        {
            return Ok(false);
        }
        let created = created_during(&files, &project, &plan_run)?;
        let open = created
            .tasks
            .iter()
            .filter(|task| task.task_status != "done");
        assign_plan_cards(&files, &project, &request, open.map(|task| task.id));
        let asking = !open_questions_of(&files.questions(&project)?, &id).is_empty();
        files.end_request_plan(&project, &id, outcome(&run, &created, asking, ended))?;
        Ok(true)
    })
    .await;
    match result {
        Ok(wrote) => {
            if wrote {
                refresh_index(state);
            }
            true
        }
        Err(_) => false,
    }
}

/// Every two seconds, record the outcome of the planning runs that ended. The record is in the
/// request's file, so a restart of the server neither loses it nor makes it twice.
pub(in crate::server) fn sweep_plan_ends(state: &Arc<AppState>) {
    let state = state.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        let mut dealt: HashSet<i64> = HashSet::new();
        loop {
            tick.tick().await;
            let since = clock::now().timestamp() - LOOK_BACK_SECONDS;
            let Ok(runs) = state.runtime.store.ended_plan_runs(since) else {
                continue;
            };
            for run in &runs {
                if dealt.contains(&run.work_id) {
                    continue;
                }
                if record(&state, run).await {
                    dealt.insert(run.work_id);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::api::request_plan_detail::{CreatedEpic, CreatedTask};

    fn run(ended_at: Option<i64>, exit_code: Option<i64>, stopped: bool) -> EndedPlanRun {
        EndedPlanRun {
            work_id: 1,
            project_id: "p".into(),
            request_id: "Q-1".into(),
            ended_at,
            exit_code,
            stopped,
        }
    }

    fn created(cards: &[i64], epic: Option<&str>) -> CreatedByPlan {
        CreatedByPlan {
            epics: epic
                .map(|id| CreatedEpic {
                    id: id.into(),
                    name: id.into(),
                })
                .into_iter()
                .collect(),
            tasks: cards
                .iter()
                .map(|id| CreatedTask {
                    id: *id,
                    title: String::new(),
                    task_status: "todo".into(),
                })
                .collect(),
        }
    }

    fn of(run: &EndedPlanRun, created: &CreatedByPlan) -> Plan {
        outcome(run, created, false, clock::now())
    }

    #[test]
    fn a_session_that_ended_well_and_made_cards_is_done() {
        let plan = of(&run(Some(5), Some(0), false), &created(&[3, 4], Some("E")));
        assert_eq!(plan.state, PlanState::Done);
        assert_eq!(plan.cards, vec![3, 4]);
        assert_eq!(plan.epic_id.as_deref(), Some("E"));
        assert_eq!(plan.failure, None);
    }

    #[test]
    fn a_failed_stopped_or_empty_session_is_told_apart() {
        let failed = of(&run(Some(5), Some(1), false), &created(&[], None));
        assert_eq!(
            (failed.state, failed.failure),
            (PlanState::Failed, Some(PlanFailure::Error))
        );
        let killed = of(&run(Some(5), None, false), &created(&[], None));
        assert_eq!(killed.failure, Some(PlanFailure::Error));
        let stopped = of(&run(Some(5), Some(0), true), &created(&[7], None));
        assert_eq!(stopped.failure, Some(PlanFailure::Stopped));
        assert_eq!(stopped.cards, vec![7], "what it made is kept");
        let closed = of(&run(None, None, false), &created(&[], None));
        assert_eq!(closed.failure, Some(PlanFailure::Stopped));
        let empty = of(&run(Some(5), Some(0), false), &created(&[], None));
        assert_eq!(empty.failure, Some(PlanFailure::Empty));
    }

    fn asking(run: &EndedPlanRun, created: &CreatedByPlan) -> Plan {
        outcome(run, created, true, clock::now())
    }

    #[test]
    fn a_session_that_left_a_question_and_made_no_card_waits_for_the_answer() {
        let plan = asking(&run(Some(5), Some(0), false), &created(&[], None));
        assert_eq!((plan.state, plan.failure), (PlanState::Awaiting, None));
        assert!(plan.ended_at.is_some());
        // An exit with an error after the question was asked still waits: the answer
        // continues the saved session.
        let errored = asking(&run(Some(5), Some(1), false), &created(&[], None));
        assert_eq!(errored.state, PlanState::Awaiting);
    }

    #[test]
    fn an_open_question_does_not_hold_a_plan_that_made_cards_or_was_stopped() {
        let made = asking(&run(Some(5), Some(0), false), &created(&[3], None));
        assert_eq!(made.state, PlanState::Done);
        let stopped = asking(&run(Some(5), Some(0), true), &created(&[], None));
        assert_eq!(
            (stopped.state, stopped.failure),
            (PlanState::Failed, Some(PlanFailure::Stopped))
        );
        let closed = asking(&run(None, None, false), &created(&[], None));
        assert_eq!(closed.state, PlanState::Failed);
    }

    fn question(id: &str, request: Option<&str>) -> crate::business::decisions::record::Question {
        crate::business::decisions::record::Question {
            id: id.into(),
            body: "Which?".into(),
            tasks: vec![],
            choices: vec![],
            recommended: None,
            reply: None,
            withdrawn_at: None,
            held_at: None,
            created_at: clock::now(),
            urgent: None,
            approval: None,
            kind: Default::default(),
            request_id: request.map(Into::into),
        }
    }

    #[test]
    fn only_the_open_decisions_of_the_request_keep_its_plan_waiting() {
        let at = clock::now();
        let mut answered = question("Q-4", Some("Q-1"));
        answered.reply = Some(crate::business::decisions::record::Reply {
            choice: None,
            text: Some("Yes.".into()),
            images: vec![],
            via: crate::business::decisions::record::AnswerVia::Ui,
            at,
            accepted_at: None,
        });
        let mut withdrawn = question("Q-5", Some("Q-1"));
        withdrawn.withdrawn_at = Some(at);
        let mut notice = question("Q-6", Some("Q-1"));
        notice.kind = crate::business::decisions::record::QuestionKind::Notice;
        let mut held = question("Q-7", Some("Q-1"));
        held.held_at = Some(at);
        let views: Vec<QuestionView> = [
            question("Q-8", Some("Q-1")),
            question("Q-2", Some("Q-1")),
            question("Q-3", Some("Q-9")),
            question("Q-10", None),
            answered,
            withdrawn,
            notice,
            held,
        ]
        .iter()
        .map(|q| QuestionView::of(q, vec![]))
        .collect();
        assert_eq!(open_questions_of(&views, "Q-1"), vec!["Q-2", "Q-7", "Q-8"]);
        assert!(open_questions_of(&views, "Q-11").is_empty());
    }
}
