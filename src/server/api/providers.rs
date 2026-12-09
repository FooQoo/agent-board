//! `GET /api/providers`: the external providers the user registered in the provider registry, for the
//! tool picker of the agent settings. The command, arguments, and variables of a provider are
//! not sent: the screen needs only what to show and what to save.

use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use serde_json::json;

use crate::server::AppState;
use crate::server::response::json_response;
use crate::system::providers::{self, ExternalProvider};

pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/api/providers", get(list_providers))
}

/// What the screen is told about one provider.
fn view(provider: &ExternalProvider) -> serde_json::Value {
    json!({
        "id": provider.id,
        "label": provider.label,
        "tool": provider.tool(),
        // Arguments of the registration that approve everything: the screen warns about them.
        "autoApproveArgs": providers::auto_approve_args(provider),
    })
}

async fn list_providers(State(state): State<Arc<AppState>>) -> Response {
    let path = providers::path_near(&state.shared);
    // Reading a small file; the registry is read again at each request, so an edit shows at once.
    let loaded = tokio::task::spawn_blocking(move || providers::load_from(&path))
        .await
        .unwrap_or_default();
    let providers: Vec<_> = loaded.providers.iter().map(view).collect();
    json_response(StatusCode::OK, &json!({ "providers": providers }))
}
