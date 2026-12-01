//! The hosts a sandboxed session may reach.

use super::*;

#[test]
fn a_publishing_session_may_read_github_actions_logs_and_nothing_more_is_added() {
    let value = sandboxed(&UserPolicy::default());
    let domains = strings(&value["sandbox"]["network"]["allowedDomains"]);
    assert_eq!(
        domains,
        [
            "crates.io",
            "static.crates.io",
            "index.crates.io",
            "registry.npmjs.org",
            "registry.yarnpkg.com",
            "github.com",
            "api.github.com",
            "uploads.github.com",
            "codeload.github.com",
            "*.githubusercontent.com",
            "*.blob.core.windows.net",
        ]
    );
    let closed = sandboxed(&UserPolicy {
        publish: false,
        ..UserPolicy::default()
    });
    let closed = strings(&closed["sandbox"]["network"]["allowedDomains"]);
    assert!(!closed.contains(&"*.blob.core.windows.net"));
}

#[test]
fn the_policy_file_can_remove_the_actions_log_host() {
    let loaded = user::parse(r#"{"allowedDomains":["!*.blob.core.windows.net","example.com"]}"#);
    assert!(loaded.notes.is_empty());
    let value = sandboxed(&loaded.policy);
    let domains = strings(&value["sandbox"]["network"]["allowedDomains"]);
    assert!(!domains.contains(&"*.blob.core.windows.net"));
    assert!(!domains.iter().any(|host| host.starts_with('!')));
    assert!(domains.contains(&"example.com") && domains.contains(&"api.github.com"));
}
