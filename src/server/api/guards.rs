//! The layers around every board route: the `Referer` policy, the Host guard
//! and the write guard.

use axum::extract::{Request, State};
use axum::http::{Method, header};
use axum::middleware::Next;
use axum::response::Response;

use super::{cli_scope, orchestrator_scope};
use crate::server::cli_secret;
use crate::server::guard::{self, header_text};
use crate::server::response::{forbidden, page_out_of_date};

/// What the guards check: the port the board listens on and the page token.
#[derive(Clone)]
pub(super) struct GuardContext {
    pub(super) port: u16,
    pub(super) token: String,
    /// The secret of the `agboard` command (`server::cli_secret`).
    pub(super) cli_secret: String,
    /// The shared folder, where an orchestrator's secret is checked.
    pub(super) shared: std::path::PathBuf,
}

impl GuardContext {
    pub(super) fn of(state: &crate::server::AppState) -> Self {
        Self {
            port: state.port,
            token: state.token.clone(),
            cli_secret: state.cli_secret.clone(),
            shared: state.shared.clone(),
        }
    }
}

tokio::task_local! {
    /// Set while an approved orchestrator's request is handled, so what it writes is marked.
    static BY_ORCHESTRATOR: bool;
}

/// Whether the request being handled is an approved orchestrator's.
pub(crate) fn by_orchestrator() -> bool {
    BY_ORCHESTRATOR.try_with(|by| *by).unwrap_or(false)
}

/// The connection an orchestrator's request was accepted as. Handlers may read it from the request
/// extensions to say who made a change.
#[derive(Debug, Clone)]
pub(crate) struct OrchestratorCaller {
    #[allow(dead_code)]
    pub(crate) connection_id: String,
}

/// Every response tells the browser not to send a `Referer`.
pub(super) async fn no_referrer(request: Request, next: Next) -> Response {
    let private_api = request.uri().path().starts_with("/api/");
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        header::REFERRER_POLICY,
        header::HeaderValue::from_static("no-referrer"),
    );
    if private_api {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static("no-store"),
        );
    }
    response
}

/// Every request, whatever the path, needs an accepted `Host`.
pub(super) async fn host_guard(
    State(context): State<GuardContext>,
    request: Request,
    next: Next,
) -> Response {
    let host = header_text(request.headers(), "host");
    if guard::host_allowed(host, context.port) {
        next.run(request).await
    } else {
        forbidden("Open the board at http://127.0.0.1:<port>/ as printed by agboard serve.")
    }
}

/// Every request that changes data needs the page's Origin, Sec-Fetch-Site and
/// token. This runs before the path, the body or the shared files are looked at, so
/// a refusal never tells whether a project or task exists. `POST /api/notify`
/// changes nothing and is open.
pub(super) async fn write_guard(
    State(context): State<GuardContext>,
    mut request: Request,
    next: Next,
) -> Response {
    let reads = matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::OPTIONS
    );
    let allowed = guard::write_allowed(request.headers(), context.port, &context.token);
    // `/api/notify` comes from a local command, which has no page token.
    let command_call = request.uri().path() == "/api/notify";
    if reads || command_call || allowed {
        next.run(request).await
    } else if request.headers().contains_key(orchestrator_scope::HEADER) {
        // Only when the page-token check failed: an approved orchestrator, on a route of its own
        // table. The Host check has already run.
        let method = request.method().clone();
        let path = request.uri().path().to_string();
        let secret = header_text(request.headers(), orchestrator_scope::HEADER)
            .unwrap_or_default()
            .to_string();
        match orchestrator_caller(&context, &method, &path, secret).await {
            Ok(caller) => {
                request.extensions_mut().insert(caller);
                BY_ORCHESTRATOR.scope(true, next.run(request)).await
            }
            Err(response) => response,
        }
    } else if request.headers().contains_key(cli_secret::HEADER) {
        // Only when the page-token check failed: the `agboard` command, on a route of its own table.
        let provided = header_text(request.headers(), cli_secret::HEADER);
        if guard::token_matches(provided, &context.cli_secret)
            && cli_scope::allowed(request.method(), request.uri().path())
        {
            cli_scope::scope(next.run(request)).await
        } else {
            forbidden(cli_scope::REFUSAL)
        }
    } else if request.headers().contains_key(crate::header_name!("token"))
        && matches!(
            guard::write_refusal(request.headers(), context.port, &context.token),
            Some(guard::Denial::Token)
        )
    {
        page_out_of_date()
    } else {
        forbidden("Changes can only be made from the board page.")
    }
}

/// Whether the request is an approved orchestrator's: its route is in the table, and its secret
/// belongs to an active orchestrator connection of the project in the URL. Activity is recorded,
/// so a chat that works is not swept as idle.
async fn orchestrator_caller(
    context: &GuardContext,
    method: &Method,
    path: &str,
    secret: String,
) -> Result<OrchestratorCaller, Response> {
    let Some(project) = orchestrator_scope::project_of(method, path) else {
        return Err(forbidden(orchestrator_scope::REFUSAL));
    };
    let shared = context.shared.clone();
    let found = tokio::task::spawn_blocking(move || {
        let project: crate::domain::ProjectId = project.parse().ok()?;
        crate::file_store::FileStore::open(&shared)
            .verify_orchestrator(&project, &secret, chrono::Utc::now())
            .ok()
            .flatten()
    })
    .await
    .ok()
    .flatten();
    found
        .map(|connection_id| OrchestratorCaller { connection_id })
        .ok_or_else(|| forbidden("This orchestrator connection is not active."))
}
