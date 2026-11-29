//! Who a chat is, found from the processes above the command: no environment variable and no
//! connection code. The command walks up its ancestors to the first process that is Claude
//! Code or Codex, and records that process, its fingerprint, and the folder it works in. The
//! secret the chat keeps to prove itself later lives in a file named after that process; only
//! the secret's digest ever reaches the board.

use std::io::Write;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::session_key::claude_key;
use crate::error::{CliError, FileAction};
use crate::file_store::qa::{Approval, ApprovalKind};
use crate::rap::scheduler::process::{self, Ancestor};

/// Where the secrets of orchestrator chats are kept, under the data area.
const SECRETS_DIR: &str = "orchestrator-secrets";
/// What an orchestrator's secret starts with.
const SECRET_PREFIX: &str = "rapo_";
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

fn base(text: &str) -> &str {
    text.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(text)
}

fn tool_named(name: &str) -> Option<&'static str> {
    match name {
        "claude" => Some("claude-code"),
        "codex" => Some("codex"),
        _ => None,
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

fn digest_hex(text: &str) -> String {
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
        working_folder: identity.working_folder.clone(),
        session_label: identity.session_label.clone(),
        session_key: identity.session_key.clone(),
        process_pid: identity.pid,
        process_fingerprint: identity.fingerprint.clone(),
        phrase: phrase_of(&digest),
        secret_digest: digest,
        chain: identity.chain.clone(),
        refused: refused.map(str::to_string),
    }
}

/// A new random secret.
pub(crate) fn new_secret() -> Result<String, CliError> {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).map_err(|error| CliError::DatabaseError {
        reason: format!("No random bytes: {error}."),
    })?;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!("{SECRET_PREFIX}{hex}"))
}

fn secret_path(data_dir: &Path, identity: &Identity) -> PathBuf {
    let hash = digest_hex(&identity.fingerprint);
    data_dir
        .join(SECRETS_DIR)
        .join(format!("{}-{}", identity.pid, &hash[..16]))
}

fn write_error(path: &Path, error: impl std::fmt::Display) -> CliError {
    CliError::FileError {
        action: FileAction::Write,
        file: format!(
            "{SECRETS_DIR}/{}",
            path.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        ),
        reason: error.to_string(),
    }
}

/// The secret this chat kept earlier, if it kept one.
pub(crate) fn load_secret(data_dir: &Path, identity: &Identity) -> Option<String> {
    std::fs::read_to_string(secret_path(data_dir, identity))
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| text.starts_with(SECRET_PREFIX))
}

/// The secret of this chat: the one kept earlier, or a new one saved for next time with mode
/// 0600 in a folder only the user can open.
pub(crate) fn load_or_create_secret(
    data_dir: &Path,
    identity: &Identity,
) -> Result<String, CliError> {
    if let Some(secret) = load_secret(data_dir, identity) {
        return Ok(secret);
    }
    let path = secret_path(data_dir, identity);
    let dir = data_dir.join(SECRETS_DIR);
    create_private_dir(&dir).map_err(|error| write_error(&path, error))?;
    remove_dead(&dir);
    let secret = new_secret()?;
    match create_private_file(&path, &secret) {
        Ok(()) => Ok(secret),
        // Another command of the same chat saved one first: use that one.
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            load_secret(data_dir, identity).ok_or_else(|| write_error(&path, error))
        }
        Err(error) => Err(write_error(&path, error)),
    }
}

/// Forget the secret of this chat.
pub(crate) fn remove_secret(data_dir: &Path, identity: &Identity) {
    let _ = std::fs::remove_file(secret_path(data_dir, identity));
}

fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

fn create_private_file(path: &Path, secret: &str) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(secret.as_bytes())
}

/// Remove the secrets of chats whose process is gone.
fn remove_dead(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let gone = name
            .split_once('-')
            .and_then(|(pid, _)| pid.parse::<u32>().ok())
            .is_some_and(|pid| process::inspect(pid).is_none());
        if gone {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests;
