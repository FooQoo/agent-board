//! What a request's planning run created, shown in the request's detail.

use std::sync::Arc;

use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::Response;

use crate::business::decisions::record::{MessageView, QuestionStatus, QuestionView};
use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::server::response::runtime_error;
use crate::server::response::runtime_error_response;
use crate::server::store::{parse_project_id, with_files};
use crate::system::runs::RequestPlanRun;

/// What a planning run created: the epics and tasks that appeared on the board while it ran.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CreatedByPlan {
    pub(super) epics: Vec<CreatedEpic>,
    pub(super) tasks: Vec<CreatedTask>,
}

#[derive(Debug, serde::Serialize)]
pub(super) struct CreatedEpic {
    pub(super) id: String,
    pub(super) name: String,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CreatedTask {
    pub(super) id: i64,
    pub(super) title: String,
    pub(super) task_status: String,
}

/// What the board held when the run was linked: the number the next task gets and the epics.
/// What exists beyond it afterwards is what the run created.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Baseline {
    next_task_id: i64,
    epics: Vec<String>,
}

impl Baseline {
    pub(super) fn of(
        files: &FileStore,
        project: &ProjectId,
    ) -> Result<Self, crate::error::CliError> {
        let board = crate::system::runs::state::view::board(files, project)?;
        Ok(Self {
            next_task_id: board.next_task_id,
            epics: board.epics.iter().map(|e| e.id.to_string()).collect(),
        })
    }

    pub(super) fn encode(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// The epics and tasks created since the run was linked, from the board's files. A run that is
/// still going counts what exists so far; one that has ended counts what appeared before it
/// ended, so a card made by a person later is not credited to it.
pub(super) fn created_during(
    files: &FileStore,
    project: &ProjectId,
    run: &RequestPlanRun,
) -> Result<CreatedByPlan, crate::error::CliError> {
    let baseline: Baseline = serde_json::from_str(&run.baseline).unwrap_or(Baseline {
        next_task_id: i64::MAX,
        epics: Vec::new(),
    });
    let to = run.ended_at.map_or(i64::MAX, |end| end.saturating_add(5));
    let before_end = |at: chrono::DateTime<chrono::Utc>| at.timestamp() <= to;
    let board = crate::system::runs::state::view::board(files, project)?;
    Ok(CreatedByPlan {
        epics: board
            .epics
            .iter()
            .filter(|epic| !baseline.epics.contains(&epic.id.to_string()))
            .filter(|epic| before_end(epic.created_at))
            .map(|epic| CreatedEpic {
                id: epic.id.to_string(),
                name: epic.name.clone(),
            })
            .collect(),
        tasks: board
            .tasks
            .iter()
            .filter(|task| task.id >= baseline.next_task_id && before_end(task.created_at))
            .map(|task| CreatedTask {
                id: task.id,
                title: task.title.clone(),
                task_status: format!("{:?}", task.task_status).to_lowercase(),
            })
            .collect(),
    })
}

/// A question the planning session of a request asked, as the request's detail lists it.
#[derive(Debug, serde::Serialize)]
pub(super) struct AskedQuestion {
    id: String,
    status: QuestionStatus,
}

/// The questions the planning session of request `id` asked, in ID order.
fn asked_for(questions: &[QuestionView], id: &str) -> Vec<AskedQuestion> {
    let mut asked: Vec<&QuestionView> = questions
        .iter()
        .filter(|q| q.request_id.as_deref() == Some(id))
        .collect();
    asked.sort_by_key(|q| q.number());
    asked
        .into_iter()
        .map(|q| AskedQuestion {
            id: q.id.clone(),
            status: q.status,
        })
        .collect()
}

/// `GET …/messages/{id}`: the message as `message_response` returns it, and for a request that
/// started a plan, the run and what it created under `plan`.
pub(super) async fn message_detail(
    State(state): State<Arc<AppState>>,
    AxumPath((raw_project, id)): AxumPath<(String, String)>,
) -> Response {
    let project = match parse_project_id(&raw_project) {
        Ok(project) => project,
        Err(error) => return runtime_error_response(&error),
    };
    let run = match state.runtime.store.request_plan_run(project.as_str(), &id) {
        Ok(run) => run,
        Err(error) => return runtime_error(error),
    };
    let Some(run) = run else {
        return crate::server::messages::message_response(state.shared.clone(), raw_project, id)
            .await;
    };
    let (pid, rid) = (project.clone(), id.clone());
    let result = with_files(&state, move |store| {
        let message = store.message(&pid, &rid)?;
        let created = created_during(&store, &pid, &run)?;
        let images = store.message_image_names(&pid, &rid);
        let questions = asked_for(&store.questions(&pid)?, &rid);
        Ok((message, (created, questions), run, images))
    })
    .await;
    match result {
        Ok((MessageView::Request(request), (created, questions), run, images)) => {
            let agent_limit = if run.ended_at.is_none() {
                state
                    .runtime
                    .scheduler
                    .queued_agent_limit(crate::system::store::WorkId(run.work_id))
                    .ok()
                    .flatten()
            } else {
                None
            };
            let (follow_up, implementation) = chain(&state, &project, &run);
            crate::server::response::json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "request": crate::server::messages::request_with_images(&request, images),
                    "plan": {
                        "workId": run.work_id,
                        "state": if run.ended_at.is_some() { "ended" } else { "running" },
                        "startedAt": run.started_at,
                        "endedAt": run.ended_at,
                        "exitCode": run.exit_code,
                        "created": created,
                        "questions": questions,
                        "agentLimit": agent_limit,
                        "reason": super::request_run::plan_reason(&state, &project, &id),
                        "implement": run.implement,
                        "followUp": follow_up,
                        "implementation": implementation,
                    },
                }),
            )
        }
        Ok((MessageView::Question(_), _, _, _)) => {
            crate::server::messages::message_response(state.shared.clone(), raw_project, id).await
        }
        Err(error) => runtime_error_response(&error),
    }
}

/// The rest of the chain of a request that asked to go on to implementation: the reason the
/// board gave once it decided (`null` while it has not, or when it started the card), and the
/// run of the card it started, with that card's number.
fn chain(
    state: &AppState,
    project: &ProjectId,
    run: &RequestPlanRun,
) -> (Option<String>, Option<serde_json::Value>) {
    let follow_up = (!run.follow_up.is_empty()).then(|| run.follow_up.clone());
    let implementation = run.follow_up_task.and_then(|task| {
        let state = state
            .runtime
            .store
            .board_run_state(project.as_str(), task)
            .ok()?;
        let mut json = serde_json::to_value(state).ok()?;
        json["taskId"] = task.into();
        Some(json)
    });
    (follow_up, implementation)
}
