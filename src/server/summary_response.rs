//! The Summary response, the same for the PC server and the monitor.
//!
//! It is built from the project's projection in the index: no file is read and nothing is
//! parsed again. The `version` is the `ETag`; a request whose `If-None-Match` names it gets
//! `304` and no body.

use std::path::Path;
use std::sync::RwLock;

use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

use super::contracts::summary::OnboardingSampleRef;
use super::contracts::{
    AcceptanceCount, DetailVersions, EpicDetailVersions, PendingChoice, Summary, SummaryEpic,
    SummaryEpicProgress, SummaryProblem, SummaryProject, SummaryTask,
};
use super::response::{json_response, runtime_error_response};
use super::run_state_cache::{ProjectStates, RunStateCache};
use super::store::{indexed_projection_in, parse_project_id};
use crate::business::store::index::ProjectIndex;
use crate::business::store::projection::Projection;

/// `GET .../projects/{id}/summary`.
pub(crate) fn respond(
    shared: &Path,
    index: &RwLock<ProjectIndex>,
    run_states: &RunStateCache,
    raw_project: &str,
    headers: &HeaderMap,
) -> Response {
    let projection = match parse_project_id(raw_project)
        .and_then(|id| indexed_projection_in(shared, index, &id))
    {
        Ok(projection) => projection,
        Err(error) => return runtime_error_response(&error),
    };
    let states = run_states.project(&projection.project_id);
    let version = states.mixed_version(&projection.version);
    let etag = format!("\"{version}\"");
    let value = HeaderValue::from_str(&etag).ok();
    let mut response = if matches_etag(headers, &etag) {
        (
            StatusCode::NOT_MODIFIED,
            [(header::CACHE_CONTROL, "no-store")],
        )
            .into_response()
    } else {
        json_response(StatusCode::OK, &summary_of(&projection, &states))
    };
    if let Some(value) = value {
        response.headers_mut().insert(header::ETAG, value);
    }
    response
}

/// Whether `If-None-Match` names this tag: a list of tags (weak ones compare as strong ones
/// do here) or `*`.
fn matches_etag(headers: &HeaderMap, etag: &str) -> bool {
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .any(|candidate| {
            candidate == "*" || candidate.strip_prefix("W/").unwrap_or(candidate) == etag
        })
}

/// The Summary a projection stands for, with the run states the server's sweep derived. The
/// archived tasks are not in it. A card the board runs shows its derived state as its
/// `agentStatus`, by the rule every reader applies (`domain::shown_state`).
pub(crate) fn summary_of(projection: &Projection, states: &ProjectStates) -> Summary {
    let blockers = super::epic_order::order_blockers(projection);
    Summary {
        project: SummaryProject {
            id: projection.project_id.clone(),
            name: projection.project_name.clone(),
            versions: projection.versions.clone(),
            release_version: projection.release_version.clone(),
        },
        version: states.mixed_version(&projection.version),
        tasks: projection
            .tasks
            .iter()
            .filter(|task| !task.archived)
            .map(|task| {
                let f = &task.fields;
                let derived = states.cards.get(&f.id);
                SummaryTask {
                    id: f.id,
                    title: f.title.clone(),
                    task_status: f.task_status,
                    agent_status: crate::domain::shown_state(derived, f.agent_status),
                    assignee: f.assignee,
                    assigned_agent: f.assigned_agent.clone(),
                    draft: f.draft,
                    external_edit: f.external_edit,
                    position: f.position,
                    epic_id: f.epic_id.clone(),
                    acceptance: AcceptanceCount {
                        done: f.acceptance_done,
                        total: f.acceptance_total,
                    },
                    acceptance_error: f.acceptance_error,
                    planned_version: f.planned_version.clone(),
                    created_at: f.created_at.clone(),
                    updated_at: f.updated_at.clone(),
                    awaiting_answer: f.awaiting_answer,
                    pending_request_id: f.pending_request_id.clone(),
                    pending_reason: f.pending_reason.clone(),
                    pending_choices: f
                        .pending_choices
                        .iter()
                        .map(|c| PendingChoice {
                            id: c.id.clone(),
                            label: c.label.clone(),
                        })
                        .collect(),
                    question_ids: f.question_ids.clone(),
                    open_question_ids: f.open_question_ids.clone(),
                    waiting_for: blockers.get(&f.id).copied(),
                    // The same rule the move applies, on the same stored values.
                    can_return_to_backlog: crate::domain::can_return_to_backlog(
                        f.task_status,
                        f.agent_status,
                        f.has_results,
                    ),
                    task_status_changed_at: f.task_status_changed_at.clone(),
                    agent_status_changed_at: crate::domain::shown_since(derived).map_or_else(
                        || f.agent_status_changed_at.clone(),
                        crate::clock::format_utc,
                    ),
                    run_state: derived.cloned(),
                    onboarding_sample: f.onboarding_sample.as_ref().map(|(run_id, ordinal)| {
                        OnboardingSampleRef {
                            run_id: run_id.clone(),
                            ordinal: *ordinal,
                        }
                    }),
                    detail_versions: DetailVersions {
                        document: task.document_version.clone(),
                        history: task.history_version.clone(),
                    },
                }
            })
            .collect(),
        epics: projection
            .epics
            .iter()
            .map(|epic| SummaryEpic {
                id: epic.fields.id.clone(),
                name: epic.fields.name.clone(),
                color: epic.fields.color.clone(),
                draft: epic.fields.draft,
                waves: epic.fields.waves.clone(),
                waves_error: epic.fields.waves_error,
                progress: SummaryEpicProgress {
                    backlog: epic.progress.backlog,
                    todo: epic.progress.todo,
                    doing: epic.progress.doing,
                    done: epic.progress.done,
                    archived: epic.progress.archived,
                    total: epic.progress.total,
                },
                detail_versions: EpicDetailVersions {
                    document: epic.document_version.clone(),
                },
            })
            .collect(),
        problems: projection
            .problems
            .iter()
            .map(|p| SummaryProblem {
                file: p.file.clone(),
                field: p.field.clone(),
                reason: p.reason.clone(),
            })
            .collect(),
        questions: projection
            .questions
            .iter()
            .map(|q| super::contracts::summary::SummaryQuestion {
                id: q.id.clone(),
                title: q.title.clone(),
                recommended_choice_id: q.recommended_choice_id.clone(),
                referenced_by: q.referenced_by.clone(),
                created_at: q.created_at.clone(),
            })
            .collect(),
        messages: projection.messages.clone(),
    }
}
