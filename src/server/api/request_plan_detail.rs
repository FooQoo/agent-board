//! What a request's planning run created, shown in the request's detail.

use std::sync::Arc;

use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::Response;

use crate::business::decisions::record::{MessageView, PlanView, QuestionStatus, QuestionView};
use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::server::response::runtime_error;
use crate::server::response::runtime_error_response;
use crate::server::store::{parse_project_id, with_files};
use crate::system::runs::RequestPlanRun;

/// What a planning run created: the epics and tasks its session made.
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

/// What the planning session of request `request_id` created: the epics and tasks whose files
/// name that request as the one whose session created them (`planRequestId`, written with the
/// item when it is created). Items created any other way, at any time, are never counted, so
/// plans that run side by side in one project keep their own cards. `saved` is the outcome
/// recorded on the request when its plan ended: its cards and epic are counted too, so a plan
/// that ended before the files named their request still shows what it made.
pub(super) fn created_by(
    files: &FileStore,
    project: &ProjectId,
    request_id: &str,
    saved: Option<&PlanView>,
) -> Result<CreatedByPlan, crate::error::CliError> {
    let ours = |item: Option<&String>| item.map(String::as_str) == Some(request_id);
    let saved_cards: &[i64] = saved.map_or(&[], |plan| plan.cards.as_slice());
    let saved_epic = saved.and_then(|plan| plan.epic_id.as_deref());
    let board = crate::system::runs::state::view::board(files, project)?;
    Ok(CreatedByPlan {
        epics: board
            .epics
            .iter()
            .filter(|epic| {
                ours(epic.plan_request_id.as_ref()) || saved_epic == Some(epic.id.as_str())
            })
            .map(|epic| CreatedEpic {
                id: epic.id.to_string(),
                name: epic.name.clone(),
            })
            .collect(),
        tasks: board
            .tasks
            .iter()
            .filter(|task| ours(task.plan_request_id.as_ref()) || saved_cards.contains(&task.id))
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
        let saved = match &message {
            MessageView::Request(request) => request.plan.as_ref(),
            MessageView::Question(_) => None,
        };
        let created = created_by(&store, &pid, &rid, saved)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business::decisions::record::PlanState;
    use crate::business::store::model::NewEpic;
    use crate::domain::{Actor, Assignee, NewTask};

    fn card(store: &FileStore, project: &ProjectId, title: &str) -> i64 {
        let new = NewTask {
            title: title.into(),
            description: String::new(),
            assignee: Assignee::Human,
            actor: Actor::Human,
            draft: None,
        };
        store
            .create_task(project, new, crate::clock::now())
            .unwrap()
            .id
    }

    #[test]
    fn items_without_a_creating_request_count_only_through_the_saved_outcome() {
        let root = tempfile::tempdir().unwrap();
        let store = FileStore::open(&root.path().join("shared"));
        let project = store
            .create_project("Demo", crate::clock::now())
            .unwrap()
            .id;
        let old = card(&store, &project, "Old plan card");
        card(&store, &project, "Made meanwhile");
        let epic = NewEpic {
            id: "OLD".into(),
            name: "Old".into(),
            color: None,
            draft: None,
            document: None,
        };
        store
            .create_epic(&project, epic, crate::clock::now())
            .unwrap();

        // Cards made outside a planning session are never credited to a plan by when they were
        // made.
        let fresh = created_by(&store, &project, "Q-1", None).unwrap();
        assert!(fresh.tasks.is_empty() && fresh.epics.is_empty());

        // A plan that ended before the files named their request shows what it recorded.
        let saved = PlanView {
            state: PlanState::Done,
            ended_at: Some(crate::clock::now()),
            cards: vec![old],
            epic_id: Some("OLD".into()),
            failure: None,
        };
        let shown = created_by(&store, &project, "Q-1", Some(&saved)).unwrap();
        let titles: Vec<&str> = shown.tasks.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["Old plan card"]);
        let epics: Vec<&str> = shown.epics.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(epics, ["OLD"]);
    }
}
