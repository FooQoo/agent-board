//! What an approved orchestrator may do over HTTP, as a default-deny table.
//!
//! An orchestrator has no page token. The write guard lets its request through only when the
//! `X-Agboard-Orchestrator` header carries the secret of an active orchestrator connection of the
//! project the URL names, and the (method, route) pair is in [`ALLOWED`]. Everything else is
//! refused: settings, notifications, the remote entrance, tokens, sleep, registering or changing
//! agents, the answers APIs, and the orchestrator routes themselves. A route added later is
//! refused until it is added here on purpose.

use axum::http::Method;

/// The header an orchestrator's secret travels in.
pub(crate) const HEADER: &str = crate::header_name!("orchestrator");

/// What the guard says to a route that is not in the table.
pub(crate) const REFUSAL: &str = "This route is not available to an orchestrator.";

/// The (method, route) pairs an orchestrator may use. `{}` matches one path segment. Each is a
/// route a person uses on the board, so the same checks decide it.
pub(crate) const ALLOWED: &[(&str, &str)] = &[
    // Run and stop a card.
    ("POST", "/api/projects/{}/tasks/{}/run"),
    ("POST", "/api/projects/{}/tasks/{}/run/stop"),
    // Start an epic's run, as its Run button does.
    ("POST", "/api/projects/{}/epics/{}/run"),
    // Delete a card.
    ("DELETE", "/api/projects/{}/tasks/{}"),
    // Hand a card to an agent.
    ("PUT", "/api/projects/{}/tasks/{}/agent"),
    // Send Backlog cards to Todo.
    ("POST", "/api/projects/{}/tasks/send"),
    ("POST", "/api/projects/{}/tasks/{}/send"),
    ("POST", "/api/projects/{}/epics/{}/send"),
    // Requests and notes.
    ("POST", "/api/projects/{}/messages/requests"),
    // Move a card, and report its agent status.
    ("POST", "/api/projects/{}/tasks/{}/move"),
    ("POST", "/api/projects/{}/tasks/{}/reorder"),
    ("POST", "/api/projects/{}/tasks/{}/agent-status"),
];

pub(super) fn matches(pattern: &str, path: &str) -> bool {
    let mut want = pattern.split('/');
    let mut have = path.split('/');
    loop {
        match (want.next(), have.next()) {
            (None, None) => return true,
            (Some("{}"), Some(segment)) if !segment.is_empty() => {}
            (Some(a), Some(b)) if a == b => {}
            _ => return false,
        }
    }
}

/// The project a request is for when an orchestrator may make it: the method and path are in
/// [`ALLOWED`]. The project is the third segment of every allowed route.
pub(crate) fn project_of(method: &Method, path: &str) -> Option<String> {
    ALLOWED
        .iter()
        .any(|(m, pattern)| *m == method.as_str() && matches(pattern, path))
        .then(|| path.split('/').nth(3).map(str::to_string))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_matches_by_segments_and_everything_else_is_refused() {
        let post = Method::POST;
        assert_eq!(
            project_of(&post, "/api/projects/abc/tasks/7/run").as_deref(),
            Some("abc")
        );
        assert_eq!(
            project_of(&post, "/api/projects/abc/epics/PLAN/run").as_deref(),
            Some("abc")
        );
        assert!(project_of(&post, "/api/projects/abc/epics/PLAN/run/stop").is_none());
        assert!(project_of(&post, "/api/projects/abc/tasks/7/run/extra").is_none());
        assert!(project_of(&Method::GET, "/api/projects/abc/tasks/7/run").is_none());
        assert!(project_of(&post, "/api/projects//tasks/7/run").is_none());
        for refused in [
            "/api/runtime/worktree-settings",
            "/api/preferences",
            "/api/projects/abc/agents",
            "/api/projects/abc/messages/answers",
            "/api/projects/abc/orchestrators/requests/Q-1/approve",
        ] {
            assert!(project_of(&post, refused).is_none(), "{refused}");
        }
    }
}
