//! What the `agboard` command may do over HTTP with the server's CLI secret, as a default-deny table.
//!
//! The command has no page token. The write guard lets its request through only when the
//! `X-Agboard-Cli` header carries the secret of this server (see `server::cli_secret`) and the
//! (method, route) pair is in [`ALLOWED`]. The request route then accepts only a request that
//! starts planning: no target card, no stop. The answers route lets the command name the answer
//! channel (`via`), which the board's pages cannot.

use axum::http::Method;

use super::orchestrator_scope::matches;

/// What the guard says to a route that is not in the table, or to a wrong secret.
pub(crate) const REFUSAL: &str = "This route is not available to the agboard command.";

/// The (method, route) pairs the command may use. `{}` matches one path segment.
const ALLOWED: &[(&str, &str)] = &[
    // `message send --plan`.
    ("POST", "/api/projects/{}/messages/requests"),
    // `message answer`: the board's answer route, so the follow-up steps run. Only the command
    // may name the answer channel (`via`).
    ("POST", "/api/projects/{}/messages/answers/multipart"),
];

/// Whether the command may use this method and path.
pub(crate) fn allowed(method: &Method, path: &str) -> bool {
    ALLOWED
        .iter()
        .any(|(m, pattern)| *m == method.as_str() && matches(pattern, path))
}

tokio::task_local! {
    /// Set while a request of the command is handled.
    static BY_CLI: bool;
}

/// Whether the request being handled came from the command with the CLI secret.
pub(crate) fn by_cli() -> bool {
    BY_CLI.try_with(|by| *by).unwrap_or(false)
}

/// Run `future` as a request of the command.
pub(super) async fn scope<F: std::future::Future>(future: F) -> F::Output {
    BY_CLI.scope(true, future).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_sending_a_request_and_answering_are_allowed() {
        assert!(allowed(
            &Method::POST,
            "/api/projects/abc/messages/answers/multipart"
        ));
        assert!(!allowed(
            &Method::POST,
            "/api/projects/abc/messages/answers"
        ));
        assert!(allowed(
            &Method::POST,
            "/api/projects/abc/messages/requests"
        ));
        for (method, path) in [
            (Method::GET, "/api/projects/abc/messages/requests"),
            (Method::POST, "/api/projects/abc/tasks/7/run"),
            (Method::POST, "/api/projects/abc/tasks/7/run/stop"),
            (Method::DELETE, "/api/projects/abc/tasks/7"),
            (Method::POST, "/api/projects/abc/messages/Q-1/plan"),
        ] {
            assert!(!allowed(&method, path), "{method} {path}");
        }
    }
}
