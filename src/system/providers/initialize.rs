//! Asking a provider who it is: start its command, send the ACP `initialize` request, and read
//! the answer. Nothing else is sent: no session is opened and nobody is signed in, so it
//! costs nothing and needs no network of its own.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::Value;

/// How long `agboard provider add` and `test` wait for the answer.
pub const INITIALIZE_WAIT: Duration = Duration::from_secs(15);

const REQUEST: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{}}}"#;

/// What a provider said about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Initialized {
    pub name: Option<String>,
    pub title: Option<String>,
    pub version: Option<String>,
    pub protocol_version: Option<i64>,
    /// `session/resume` is advertised.
    pub resume: bool,
    /// `session/load` is advertised.
    pub load_session: bool,
    /// The provider takes a note into a running turn (`_meta.steering`).
    pub steering: bool,
    /// The sign-in methods it names, as `id (name)`.
    pub auth_methods: Vec<String>,
}

impl Initialized {
    /// The capabilities as short words, for a person to read.
    pub fn capabilities(&self) -> Vec<&'static str> {
        let mut found = Vec::new();
        if self.resume {
            found.push("session/resume");
        }
        if self.load_session {
            found.push("session/load");
        }
        if self.steering {
            found.push("steering");
        }
        found
    }
}

fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Read the `result` of an `initialize` reply.
pub fn read_result(result: &Value) -> Initialized {
    let info = &result["agentInfo"];
    let caps = &result["agentCapabilities"];
    Initialized {
        name: text(&info["name"]),
        title: text(&info["title"]),
        version: text(&info["version"]),
        protocol_version: result["protocolVersion"].as_i64(),
        resume: caps["sessionCapabilities"]
            .get("resume")
            .is_some_and(|v| !v.is_null()),
        load_session: caps["loadSession"].as_bool().unwrap_or(false),
        steering: result["_meta"]["steering"]["supported"]
            .as_bool()
            .unwrap_or(false),
        auth_methods: result["authMethods"]
            .as_array()
            .map(|methods| {
                methods
                    .iter()
                    .filter_map(|m| {
                        let id = text(&m["id"])?;
                        Some(match text(&m["name"]) {
                            Some(name) => format!("{id} ({name})"),
                            None => id,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// Start `command` with `args` and `env`, send `initialize`, and wait up to `wait` for the
/// reply. The child is ended before this returns.
pub fn initialize(
    command: &str,
    args: &[String],
    env: &BTreeMap<String, String>,
    wait: Duration,
) -> Result<Initialized, String> {
    let mut child = crate::foundation::process::spawn_group(
        Command::new(command)
            .args(args)
            .envs(env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    )
    .map_err(|e| format!("{command} cannot be started: {e}"))?;
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        crate::foundation::process::kill_group(child.id());
        let _ = child.kill();
        return Err(format!("{command} has no stdio"));
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(reply) = serde_json::from_str::<Value>(&line)
                && reply["id"] == 0
            {
                let _ = tx.send(reply);
                return;
            }
        }
    });
    let sent = writeln!(stdin, "{REQUEST}").and_then(|()| stdin.flush());
    let reply = match sent {
        Ok(()) => rx.recv_timeout(wait).ok(),
        Err(_) => None,
    };
    drop(stdin);
    // The tools it started go too, as the whole group.
    crate::foundation::process::kill_group(child.id());
    let _ = child.kill();
    let _ = child.wait();
    match reply {
        Some(reply) if reply.get("result").is_some() => Ok(read_result(&reply["result"])),
        Some(reply) => Err(format!("{command} refused initialize: {}", reply["error"])),
        None => Err(format!(
            "{command} did not answer initialize within {} seconds",
            wait.as_secs()
        )),
    }
}
