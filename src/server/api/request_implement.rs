//! A request that asked to go on to implementation: when its planning session ends well and
//! made exactly one card in Todo, the board starts that card the way "Run now" does. Anything
//! else is recorded as the reason shown in the request, and nothing is started.

use std::sync::Arc;
use std::time::Duration;

use super::board_run_start::{Refusal, StartError, start_board_run};
use super::rap::now_secs;
use super::rap_bridge::task_provider;
use super::request_plan_detail::created_during;
use super::request_plan_end::assign_plan_cards;
use crate::domain::{Assignee, ProjectId};
use crate::file_store::qa::MessageView;
use crate::rap::{PendingImplementation, RapStore};
use crate::server::AppState;
use crate::server::store::with_files;

/// How long a start that is refused for a busy session or workspace is tried again after the
/// planning session ended: the ended session is released a moment after its exit is recorded.
const RETRY_SECONDS: i64 = 60;

/// What the board decided for a planning run that asked to go on to implementation.
enum Decision {
    /// Recorded: the reason shown in the request and the card that was started, if any.
    Done(String, Option<i64>),
    /// Not decidable yet; looked at again at the next sweep.
    Retry,
}

/// Every two seconds, decide the follow-up of the planning runs that ended. The decision is
/// kept in `rap.db`, so a restart of the server neither loses it nor makes it twice.
pub(in crate::server) fn sweep_implementations(state: &Arc<AppState>) {
    let state = state.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        loop {
            tick.tick().await;
            let Ok(pending) = state.rap.store.pending_implementations() else {
                continue;
            };
            for run in pending {
                follow_up(&state, &run).await;
            }
        }
    });
}

async fn follow_up(state: &Arc<AppState>, run: &PendingImplementation) {
    let store: &RapStore = &state.rap.store;
    if let Decision::Done(reason, task) = decide(state, run).await {
        let _ = store.record_follow_up(run.work_id, now_secs(), &reason, task);
        state.rap.notify("planning_followed_up", None, None);
    }
}

async fn decide(state: &Arc<AppState>, run: &PendingImplementation) -> Decision {
    if run.exit_code != Some(0) {
        return Decision::Done(
            "The planning session did not end well; no card was started.".to_owned(),
            None,
        );
    }
    let Ok(project) = run.project_id.parse::<ProjectId>() else {
        return Decision::Done("The project is not available.".to_owned(), None);
    };
    let Ok(Some(plan)) = state
        .rap
        .store
        .request_plan_run(&run.project_id, &run.request_id)
    else {
        return Decision::Retry;
    };
    let pid = project.clone();
    let created = with_files(state, move |files| created_during(&files, &pid, &plan)).await;
    let Ok(created) = created else {
        return Decision::Retry;
    };
    if !created.epics.is_empty() || created.tasks.len() > 1 {
        return Decision::Done(
            "The plan has several cards; sent to Backlog.".to_owned(),
            None,
        );
    }
    let Some(card) = created.tasks.first() else {
        return Decision::Done(
            "The planning session created no card; nothing was started.".to_owned(),
            None,
        );
    };
    let id = card.id;
    if card.task_status != "todo" {
        return Decision::Done(
            format!(
                "The card is in {}, not Todo; it was not started.",
                card.task_status
            ),
            None,
        );
    }
    start_card(state, run, &project, id).await
}

async fn start_card(
    state: &Arc<AppState>,
    run: &PendingImplementation,
    project: &ProjectId,
    id: i64,
) -> Decision {
    let (pid, request_id) = (project.clone(), run.request_id.clone());
    let checked = with_files(state, move |files| {
        // The card runs with the agent the request chose; the end of the plan may not have
        // given it that agent yet.
        if let MessageView::Request(request) = files.message(&pid, &request_id)? {
            assign_plan_cards(&files, &pid, &request, [id]);
        }
        let task = files.task(&pid, id)?;
        let provider = task_provider(&files, &pid, id)?;
        Ok((task.assignee, provider.is_some()))
    })
    .await;
    match checked {
        Ok((Assignee::Ai, true)) => {}
        Ok((Assignee::Ai, false)) => {
            return Decision::Done(
                "The card's agent has no tool set; it was not started.".to_owned(),
                None,
            );
        }
        Ok((Assignee::Human, _)) => {
            return Decision::Done(
                "The card is assigned to a person; it was not started.".to_owned(),
                None,
            );
        }
        Err(_) => return Decision::Retry,
    }
    let (shared, pid) = (state.clone(), project.clone());
    let started = tokio::task::spawn_blocking(move || start_board_run(&shared, &pid, id)).await;
    let reason = match started {
        Ok(Ok(_)) => return Decision::Done(String::new(), Some(id)),
        Ok(Err(StartError::Refused { kind, reason })) => {
            // A busy session or workspace is released a moment after the planning run ends.
            if kind == Refusal::Busy && now_secs() - run.ended_at < RETRY_SECONDS {
                return Decision::Retry;
            }
            reason
        }
        Ok(Err(StartError::Cli(error))) => error.to_string(),
        Ok(Err(StartError::Rap(error))) => error.to_string(),
        Err(error) => error.to_string(),
    };
    Decision::Done(format!("The card was not started: {reason}"), None)
}
