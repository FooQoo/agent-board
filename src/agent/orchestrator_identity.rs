//! Who a chat is, found from the processes above the command: no environment variable and no
//! connection code. The command walks up its ancestors to the first process that is Claude
//! Code or Codex, and records that process, its fingerprint, and the folder it works in. The
//! secret the chat keeps to prove itself later lives in a file named after that process; only
//! the secret's digest ever reaches the board.

use sha2::{Digest, Sha256};

use super::session_key::claude_key;
use crate::business::decisions::record::{Approval, ApprovalKind, ReportScope, clip};
use crate::error::CliError;
use crate::foundation::process::{self, Ancestor};

/// What an orchestrator's secret starts with.
pub(super) const SECRET_PREFIX: &str = "orch_";
/// Programs that run a script: for them the script is what names the session.
const INTERPRETERS: [&str; 6] = ["node", "bun", "deno", "sh", "bash", "zsh"];
/// An environment variable that names the Claude Code session, when the tool sets one.
const CLAUDE_SESSION_ENV: &str = "CLAUDE_CODE_SESSION_ID";

/// The chat a command runs in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Identity {
    /// `claude-code` or `codex`.
    pub tool: &'static str,
    pub pid: u32,
    pub fingerprint: String,
    pub working_folder: String,
    pub session_key: String,
    pub session_label: String,
    /// The fingerprints from the command's parent up to the chat's process.
    pub chain: Vec<String>,
}

/// The last part of a path, with either separator, and without the `.exe` that Windows
/// executables end in.
fn base(text: &str) -> &str {
    let name = text
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(text);
    match name.len().checked_sub(4) {
        Some(stem) if name.is_char_boundary(stem) && name[stem..].eq_ignore_ascii_case(".exe") => {
            &name[..stem]
        }
        _ => name,
    }
}

/// The tool an executable name is. Windows names are not case-sensitive.
fn tool_named(name: &str) -> Option<&'static str> {
    if name.eq_ignore_ascii_case("claude") {
        Some("claude-code")
    } else if name.eq_ignore_ascii_case("codex") {
        Some("codex")
    } else {
        None
    }
}

/// The tool a process is, from its executable, or from the script an interpreter runs, or from
/// a folder of the executable's path (a versioned install keeps `claude` in a folder name).
fn tool_of(process: &Ancestor) -> Option<&'static str> {
    let command = base(&process.command);
    if let Some(tool) = tool_named(command) {
        return Some(tool);
    }
    let mut words = process.arguments.split_whitespace();
    let first = words.next()?;
    if let Some(tool) = tool_named(base(first)) {
        return Some(tool);
    }
    if INTERPRETERS.contains(&command) || INTERPRETERS.contains(&base(first)) {
        return words.next().and_then(|script| tool_named(base(script)));
    }
    first
        .split('/')
        .rev()
        .skip(1)
        .find_map(tool_named)
        .filter(|_| first.starts_with('/'))
}

pub(super) fn digest_hex(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The identity of the chat at the end of `ancestors` (nearest first), or `None` when no
/// ancestor is Claude Code or Codex. `claude_session` is the ID Claude Code gave its session,
/// when the environment names one.
pub(crate) fn identify(
    ancestors: &[Ancestor],
    working_folder: &str,
    claude_session: Option<&str>,
) -> Option<Identity> {
    let at = ancestors.iter().position(|a| tool_of(a).is_some())?;
    let found = &ancestors[at];
    let tool = tool_of(found)?;
    let fingerprint_hash = digest_hex(&found.fingerprint);
    let short = &fingerprint_hash[..8];
    let (session_key, session_label) = match claude_session {
        Some(id) if tool == "claude-code" => {
            let key = claude_key(id);
            let label = format!("claude {}", key.trim_start_matches("claude:"));
            (key, label)
        }
        _ => (
            format!("{tool}:{}:{short}", found.pid),
            format!("{tool} {} {short}", found.pid),
        ),
    };
    Some(Identity {
        tool,
        pid: found.pid,
        fingerprint: found.fingerprint.clone(),
        working_folder: working_folder.to_string(),
        session_key,
        session_label,
        chain: ancestors[..=at]
            .iter()
            .map(|a| a.fingerprint.clone())
            .collect(),
    })
}

/// The identity of the chat this command runs in, found from its real ancestors.
pub(crate) fn detect() -> Result<(Identity, Vec<Ancestor>), CliError> {
    let ancestors = process::ancestors(std::process::id());
    let folder = std::env::current_dir()
        .ok()
        .map(|dir| dir.display().to_string())
        .unwrap_or_default();
    let session = std::env::var(CLAUDE_SESSION_ENV)
        .ok()
        .filter(|id| !id.trim().is_empty());
    identify(&ancestors, &folder, session.as_deref())
        .map(|identity| (identity, ancestors))
        .ok_or_else(|| CliError::OrchestratorRefused {
            reason: "no_session".into(),
        })
}

/// The SHA-256 digest of a secret, as the board keeps it.
pub(crate) fn digest_of_secret(secret: &str) -> String {
    digest_hex(secret)
}

/// The words the chat shows and the board shows next to the request. They come from the
/// digest, so a repeated request shows the same words, and prove nothing.
pub(crate) fn phrase_of(digest: &str) -> String {
    const WORDS: [&str; 32] = [
        "amber", "birch", "cedar", "coral", "dune", "ember", "fern", "flint", "glade", "harbor",
        "iris", "jade", "kelp", "lark", "maple", "moss", "nectar", "olive", "pearl", "quartz",
        "reef", "sage", "tide", "umber", "vale", "willow", "yarrow", "zephyr", "ash", "brook",
        "clover", "delta",
    ];
    let bytes: Vec<u8> = (0..6)
        .map(|i| u8::from_str_radix(&digest[i * 2..i * 2 + 2], 16).unwrap_or(0))
        .collect();
    (0..3)
        .map(|i| WORDS[usize::from(bytes[i * 2]) % WORDS.len()])
        .collect::<Vec<_>>()
        .join("-")
}

/// The approval block a request carries. `refused` marks a request the board turns away.
pub(crate) fn approval_of(identity: &Identity, secret: &str, refused: Option<&str>) -> Approval {
    let digest = digest_of_secret(secret);
    Approval {
        kind: ApprovalKind::Orchestrator,
        tool: identity.tool.to_string(),
        // The chat controls these: bounded, and a long folder keeps its end.
        working_folder: clip(&identity.working_folder, true),
        session_label: clip(&identity.session_label, false),
        session_key: clip(&identity.session_key, false),
        process_pid: identity.pid,
        process_fingerprint: identity.fingerprint.clone(),
        phrase: phrase_of(&digest),
        secret_digest: digest,
        chain: identity.chain.clone(),
        refused: refused.map(str::to_string),
        report: None,
    }
}

/// The approval block of a request to write one report to a card. Its words come from the
/// secret and the report, so each report shows its own words and asking again shows the same.
pub(crate) fn report_approval_of(
    identity: &Identity,
    secret: &str,
    report: ReportScope,
) -> Approval {
    let mut approval = approval_of(identity, secret, None);
    approval.kind = ApprovalKind::ResultReturn;
    approval.phrase = phrase_of(&digest_hex(&format!(
        "{}\0{}\0{}",
        approval.secret_digest, report.task_id, report.key
    )));
    approval.report = Some(report);
    approval
}

/// A new random secret.
pub(super) fn new_secret() -> Result<String, CliError> {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).map_err(|error| CliError::DatabaseError {
        reason: format!("No random bytes: {error}."),
    })?;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!("{SECRET_PREFIX}{hex}"))
}

mod secret;
pub(crate) use secret::{load_or_create_secret, load_secret, remove_secret};
#[cfg(test)]
mod tests;
