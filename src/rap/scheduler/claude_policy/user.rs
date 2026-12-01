//! The optional policy file `<data dir>/agent-policy.json`, merged over the built-in defaults.
//!
//! ```json
//! { "deny": [], "allow": [], "allowWrite": [], "allowedDomains": [],
//!   "sandbox": "auto", "allowScriptRunners": true, "publish": true, "codexPublish": true,
//!   "codexSubagents": false, "autoRecovery": true }
//! ```
//!
//! Every field is optional. A file that cannot be read as these fields never fails a run: an
//! unknown key, a field of the wrong type, or a file that is not JSON is skipped with a note,
//! and the defaults stay.

use std::path::Path;

use serde_json::Value;

pub const FILE_NAME: &str = "agent-policy.json";

/// The user's choices. The lists add to the defaults and the switches override them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserPolicy {
    pub deny: Vec<String>,
    pub allow: Vec<String>,
    pub allow_write: Vec<String>,
    /// Hosts to add; an entry `!<host>` removes that built-in host instead.
    pub allowed_domains: Vec<String>,
    /// `false` when the file says `"sandbox": "off"`: the session runs on the allow-list.
    pub sandbox: bool,
    /// Whether to explicitly allow Python and Perl when the sandbox is available.
    pub allow_script_runners: bool,
    /// Whether the session may push its branch and use `gh` for its pull request.
    pub publish: bool,
    /// Whether a Codex execution session may publish too: push its branch and open the pull
    /// request, never merge it. On by default; Codex has no domain list and runs commands inside its sandbox without asking the board,
    /// so `"codexPublish": false` keeps its network closed.
    pub codex_publish: bool,
    /// Whether a Codex session outside an epic's parent session may use subagents. Off by
    /// default: a user's global skills would otherwise start them on their own.
    pub codex_subagents: bool,
    /// Whether the board resumes stopped runs by itself and hands a card to another agent at a
    /// usage limit. On by default; `"autoRecovery": false` turns all of it off.
    pub auto_recovery: bool,
}

impl Default for UserPolicy {
    fn default() -> Self {
        Self {
            deny: Vec::new(),
            allow: Vec::new(),
            allow_write: Vec::new(),
            allowed_domains: Vec::new(),
            sandbox: true,
            allow_script_runners: true,
            publish: true,
            codex_publish: true,
            codex_subagents: false,
            auto_recovery: true,
        }
    }
}

/// What a read of the policy file gave: the policy, and one note for everything that was
/// skipped.
pub struct Loaded {
    pub policy: UserPolicy,
    pub notes: Vec<String>,
}

pub fn load(data_dir: &Path) -> Loaded {
    let path = data_dir.join(FILE_NAME);
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Loaded {
            policy: UserPolicy::default(),
            notes: Vec::new(),
        },
        Err(error) => defaults_with(format!(
            "{FILE_NAME} cannot be read ({error}); using defaults"
        )),
    }
}

fn defaults_with(note: String) -> Loaded {
    Loaded {
        policy: UserPolicy::default(),
        notes: vec![note],
    }
}

pub fn parse(text: &str) -> Loaded {
    let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(text) else {
        return defaults_with(format!("{FILE_NAME} is not a JSON object; using defaults"));
    };
    let mut loaded = Loaded {
        policy: UserPolicy::default(),
        notes: Vec::new(),
    };
    for (key, value) in &fields {
        let policy = &mut loaded.policy;
        let applied = match key.as_str() {
            "deny" => strings(value).map(|list| policy.deny = list),
            "allow" => strings(value).map(|list| policy.allow = list),
            "allowWrite" => strings(value).map(|list| policy.allow_write = list),
            "allowedDomains" => strings(value).map(|list| policy.allowed_domains = list),
            "sandbox" => match value.as_str() {
                Some("auto") => {
                    policy.sandbox = true;
                    Some(())
                }
                Some("off") => {
                    policy.sandbox = false;
                    Some(())
                }
                _ => None,
            },
            "publish" => value.as_bool().map(|flag| policy.publish = flag),
            "allowScriptRunners" => value
                .as_bool()
                .map(|flag| policy.allow_script_runners = flag),
            "codexPublish" => value.as_bool().map(|flag| policy.codex_publish = flag),
            "codexSubagents" => value.as_bool().map(|flag| policy.codex_subagents = flag),
            "autoRecovery" => value.as_bool().map(|flag| policy.auto_recovery = flag),
            _ => {
                loaded
                    .notes
                    .push(format!("{FILE_NAME}: ignoring the unknown key \"{key}\""));
                continue;
            }
        };
        if applied.is_none() {
            loaded.notes.push(format!(
                "{FILE_NAME}: ignoring \"{key}\", its value is not valid"
            ));
        }
    }
    loaded
}

fn strings(value: &Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(str::to_owned))
        .collect()
}
