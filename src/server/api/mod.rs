//! The board router and its routes; the handlers live in the submodules, grouped as the routes are.

mod agents;
mod archive;
mod archive_page;
pub(crate) mod board_run_start;
pub(crate) mod card_session;
pub(crate) mod card_workspace;
mod cli_scope;
mod detail;
mod docs;
mod draft_wire;
mod epic_attachments;
mod epics;
mod finish;
mod guards;
mod local;
mod messages;
mod monitor_connections;
mod multipart;
mod notes;
mod notification_settings;
mod onboarding;
pub(crate) mod orchestrator_scope;
mod orchestrators;
mod pages;
mod preferences;
mod projects;
mod providers;
pub(in crate::server) mod request_implement;
pub(in crate::server) mod request_plan;
mod request_plan_detail;
pub(in crate::server) mod request_plan_end;
pub(crate) mod request_run;
pub(crate) mod resume_note;
mod run_brief;
pub(crate) mod run_log;
pub(crate) mod run_publish;
pub(crate) mod run_stop;
mod runtime;
mod runtime_actions;
pub(crate) mod runtime_bridge;
mod send;
mod summaries;
mod summary;
mod task_acceptance;
mod task_attachments;
mod task_edit;
mod task_multipart;
mod tasks;
mod version_plan;
mod versions;
mod worktree_settings;
mod worktrees;

use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get, patch, post, put};
use axum::{http::StatusCode, middleware, response::Response};

use super::{AppState, events, response::error_response};
use crate::file_store::ApprovedVia;
use archive::*;
use archive_page::archive;
use detail::{epic_detail, task_detail};
use docs::*;
use finish::Finish;
pub(crate) use guards::by_orchestrator;
use guards::{GuardContext, host_guard, write_guard};
use messages::*;
use notes::list_task_notes;
use onboarding::*;
use pages::*;
use projects::*;
use summaries::{dismiss_summary, list_summaries};
use summary::summary;
use task_acceptance::*;
use task_attachments::*;
use task_edit::*;
use task_multipart::*;
use tasks::*;
use version_plan::{set_epic_version, set_task_version};
use versions::{add_version, generate_release_doc, get_versions, set_release_version};
use {epic_attachments::*, epics::*};

/// The board router of the local entrance: the Host guard, the write guard and the page token.
pub(crate) fn router(state: Arc<AppState>) -> Router {
    let guard_context = GuardContext::of(&state);
    routes(get(index), ApprovedVia::Local)
        .merge(local::routes())
        .layer(middleware::from_fn_with_state(
            guard_context.clone(),
            write_guard,
        ))
        .layer(middleware::from_fn_with_state(guard_context, host_guard))
        .finish(state)
}

/// The board router behind the ngrok entrance. The entrance has already checked the public Host,
/// the session, the Origin and the CSRF token, so the local guards and the page token are not
/// used here. Whatever acts on the PC itself (see `local`) is not part of this router.
pub(crate) fn remote_router(state: Arc<AppState>) -> Router {
    routes(get(remote_index), ApprovedVia::Phone).finish(state)
}

fn routes(
    index_page: axum::routing::MethodRouter<Arc<AppState>>,
    via: ApprovedVia,
) -> Router<Arc<AppState>> {
    Router::new()
        .route("/", index_page)
        .route("/assets/{name}", get(asset))
        .route("/docs-sandbox", get(docs_sandbox))
        .route("/docs-sandbox/{name}", get(docs_sandbox_asset))
        .route("/manifest.webmanifest", get(crate::server::pwa::manifest))
        .route("/sw.js", get(crate::server::pwa::service_worker))
        .route("/logo.png", get(logo_png))
        .route("/logo-white.png", get(logo_white_png))
        .route("/home-icon-180.png", get(home_icon_180_png))
        .route("/home-icon-192.png", get(home_icon_192_png))
        .route("/home-icon-512.png", get(home_icon_512_png))
        .route("/api/events", get(events::events))
        .route("/api/projects", get(projects))
        .route("/api/projects/{project_id}/archive", get(archive))
        .route("/api/projects/{project_id}/summary", get(summary))
        .merge(agents::routes().merge(providers::routes()))
        .merge(orchestrators::routes(via))
        .merge(runtime::routes())
        .route(
            "/api/projects/{project_id}/tasks/{id}/detail",
            get(task_detail),
        )
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/detail",
            get(epic_detail),
        )
        .route("/api/projects/{project_id}/tasks", post(create_task))
        .route(
            "/api/projects/{project_id}/tasks/multipart",
            post(create_task_multipart),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}",
            delete(delete_task).patch(edit_task),
        )
        .route(
            "/api/projects/{project_id}/tasks/archive-done",
            post(archive_done),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/archive",
            post(archive_task),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/restore",
            post(restore_task),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/multipart",
            patch(edit_task_multipart),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/attachments",
            get(list_task_attachments)
                .post(add_task_attachment)
                .patch(edit_task_multipart),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/notes",
            get(list_task_notes),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/results",
            get(list_task_results).post(record_publication),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/attachments/{attachment_id}",
            get(get_task_attachment).delete(delete_task_attachment),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/epic",
            put(set_task_epic),
        )
        .route(
            "/api/projects/{project_id}/epics",
            get(list_epics).post(create_epic),
        )
        .route(
            "/api/projects/{project_id}/epics/{epic_id}",
            get(get_epic).patch(update_epic).delete(delete_epic),
        )
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/attachments",
            get(list_epic_attachments).post(add_epic_attachment),
        )
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/attachments/{attachment_id}",
            get(get_epic_attachment).delete(delete_epic_attachment),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/draft",
            put(set_draft),
        )
        .merge(task_edit::external_edit_route())
        .merge(send::routes())
        .route(
            "/api/projects/{project_id}/versions",
            get(get_versions).post(add_version),
        )
        .route(
            "/api/projects/{project_id}/versions/release",
            put(set_release_version),
        )
        .route(
            "/api/projects/{project_id}/release-doc",
            post(generate_release_doc),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/planned-version",
            put(set_task_version),
        )
        .route(
            "/api/projects/{project_id}/epics/{epic_id}/planned-version",
            post(set_epic_version),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/acceptance/{condition}",
            put(set_acceptance),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/move",
            post(move_task),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/reorder",
            post(reorder_task),
        )
        .route(
            "/api/projects/{project_id}/tasks/{id}/agent-status",
            post(set_agent_status),
        )
        .route("/api/projects/{project_id}/messages", get(message_list))
        .route(
            "/api/projects/{project_id}/messages/answers",
            post(message_answers),
        )
        .route(
            "/api/projects/{project_id}/messages/answers/multipart",
            post(message_answers_multipart),
        )
        .route(
            "/api/projects/{project_id}/messages/requests",
            post(message_send_request),
        )
        .route(
            "/api/projects/{project_id}/messages/settled",
            get(message_settled),
        )
        .route(
            "/api/projects/{project_id}/messages/{message_id}",
            get(request_plan_detail::message_detail),
        )
        .route(
            "/api/projects/{project_id}/messages/{message_id}/set-aside",
            post(message_set_aside),
        )
        .route(
            "/api/projects/{project_id}/messages/{message_id}/plan",
            post(request_plan::plan_request),
        )
        .merge(request_run::routes())
        .route(
            "/api/projects/{project_id}/messages/{message_id}/attachments/{name}",
            get(message_attachment),
        )
        .route(
            "/api/projects/{project_id}/messages/{message_id}/withdraw",
            post(message_withdraw),
        )
        .route("/api/projects/{project_id}/summaries", get(list_summaries))
        .route(
            "/api/projects/{project_id}/summaries/{summary_id}/dismiss",
            post(dismiss_summary),
        )
        .route("/api/onboarding", get(get_onboarding))
        .route("/api/onboarding/seen", post(mark_onboarding_seen))
        .route("/api/projects/{project_id}/docs/tree", get(get_docs_tree))
        .route("/api/projects/{project_id}/docs/file", get(get_docs_file))
        .route(
            "/api/projects/{project_id}/docs/assets",
            get(get_docs_asset),
        )
        .route("/api/health", get(health))
        .merge(preferences::routes())
}

/// A task ID from the URL; one that cannot be a task is `task_not_found`.
fn parse_task_id(raw: &str) -> Result<i64, Box<Response>> {
    raw.parse::<i64>().map_err(|_| {
        Box::new(error_response(
            StatusCode::NOT_FOUND,
            "task_not_found",
            "task not found.",
            "Task ID is invalid.",
        ))
    })
}
