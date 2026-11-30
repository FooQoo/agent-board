//! What a provider reports about the machine it runs on, which a fixture must not keep: the
//! installed plugins, skills, and servers, the account plan, the terminal and system version,
//! the other folders the user works in, and what a hook or a warning printed. The shape of
//! each line stays, so a replay still parses it.

use serde_json::Value;

/// Keys whose list names what is installed or open on this machine.
const LIST_KEYS: [&str; 7] = [
    "additional_directories",
    "mcp_servers",
    "skills",
    "agents",
    "slash_commands",
    "plugins",
    "memory_paths",
];

/// Keys whose value is replaced wherever they occur.
const VALUE_KEYS: [(&str, &str); 3] = [
    ("planType", "<PLAN>"),
    ("userAgent", "<USER-AGENT>"),
    ("messaging_socket_path", "<SOCKET>"),
];

/// Scrub one line of JSON; a line that is not a JSON object is returned as it is.
pub fn scrub(line: &str) -> String {
    let relevant = LIST_KEYS
        .iter()
        .chain(
            [
                "tools",
                "runtimeWorkspaceRoots",
                "writableRoots",
                "usedPercent",
            ]
            .iter(),
        )
        .chain(VALUE_KEYS.iter().map(|(k, _)| k))
        .any(|k| line.contains(&format!("\"{k}\"")))
        || [
            "hook_response",
            "configWarning",
            "\"warning\"",
            "startupStatus",
        ]
        .iter()
        .any(|m| line.contains(m));
    if !relevant {
        return line.to_owned();
    }
    let Ok(mut value) = serde_json::from_str::<Value>(line) else {
        return line.to_owned();
    };
    scrub_events(&mut value);
    walk(&mut value);
    value.to_string()
}

/// The lines that carry free text from the machine's own setup.
fn scrub_events(value: &mut Value) {
    let method = value["method"].as_str().map(str::to_owned);
    let kind = value["subtype"].as_str().map(str::to_owned);
    let blank = |target: &mut Value, keys: &[&str], with: &str| {
        for key in keys {
            if target[key].is_string() {
                target[key] = Value::String(with.to_owned());
            }
        }
    };
    match (method.as_deref(), kind.as_deref()) {
        (Some("configWarning" | "warning"), _) => {
            blank(
                &mut value["params"],
                &["summary", "details", "message"],
                "<CONFIG-WARNING>",
            );
        }
        (Some("mcpServer/startupStatus/updated"), _) => {
            blank(&mut value["params"], &["name"], "<MCP-SERVER>");
            blank(&mut value["params"], &["error"], "<ERROR>");
        }
        (_, Some("hook_response")) => blank(value, &["output", "stdout", "stderr"], ""),
        _ => {}
    }
}

fn walk(value: &mut Value) {
    match value {
        Value::Object(object) => {
            for (key, child) in object.iter_mut() {
                if LIST_KEYS.contains(&key.as_str()) {
                    *child = Value::Array(Vec::new());
                } else if let Some((_, with)) = VALUE_KEYS.iter().find(|(k, _)| k == key) {
                    *child = Value::String((*with).to_owned());
                } else if key == "usedPercent" {
                    *child = Value::from(0);
                } else if key == "tools" {
                    if let Value::Array(tools) = child {
                        tools.retain(|t| t.as_str().is_some_and(|t| !t.starts_with("mcp__")));
                    }
                } else if key == "runtimeWorkspaceRoots" || key == "writableRoots" {
                    if let Value::Array(roots) = child {
                        roots.retain(|r| r.as_str().is_some_and(|r| r.starts_with("<WORKSPACE>")));
                    }
                } else {
                    walk(child);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(walk),
        _ => {}
    }
}
