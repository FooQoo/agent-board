//! Lamp through the remote entrance: the board is read behind the passcode session, and the event
//! route, which acts on the PC itself, is not served there.

#[path = "support/mobile_monitor.rs"]
mod support;

use std::time::Duration;

use serde_json::Value;
use support::{ORIGIN, Running, home};

#[test]
fn the_lamp_is_read_only_through_the_entrance_and_needs_a_session() {
    let home = home();
    let server = Running::start(home.path());
    let body =
        r#"{"source":"codex","session":"s","project":"shop","state":"waiting","reason":"reply"}"#;
    // The hook posts on the local listener.
    let posted = board_core::interact::notify::post_json(
        server.local.port(),
        "/api/lamp/events",
        body,
        Duration::from_secs(5),
    );
    assert_eq!(posted, Some(204));

    for path in ["/api/lamp/sessions", "/api/lamp/stream"] {
        let reply = server.request("GET", path, &[], "");
        assert_eq!(reply.status, 401, "{path}: {}", reply.body);
    }
    let session = server.session();
    let reply = server.get(&session, "/api/lamp/sessions");
    assert_eq!(reply.status, 200, "{}", reply.body);
    let shown: Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(shown["sessions"][0]["project"], "shop");

    let write = server.write(&session, "POST", "/api/lamp/events", body);
    assert_eq!(write.status, 404, "{}", write.body);
    // Without the CSRF token a change is refused before any route is looked up.
    let bare = server.request(
        "POST",
        "/api/lamp/events",
        &[
            ("Cookie", &session.cookie),
            ("Origin", ORIGIN),
            ("Content-Type", "application/json"),
        ],
        body,
    );
    assert_eq!(bare.status, 403);
}
