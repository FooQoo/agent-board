//! External ACP providers: any CLI that speaks the Agent Client Protocol over stdio, registered
//! by the user in the `providers` row of `<data dir>/agboard.db`. The board never names or ships a provider of
//! this kind; it only reads the registry and starts the command the user wrote.
//!
//! The file is a JSON array of objects:
//!
//! | key | meaning |
//! | --- | --- |
//! | `id` | a slug (`a-z`, `0-9`, `-`, `_`), the provider's name in the scheduler and the agent tool `external:<id>` |
//! | `label` | the name shown in the settings screen |
//! | `command`, `args`, `env` | what to start, and with which arguments and variables |
//! | `resume` | `resume`, `load`, or `none`; absent means what `initialize` advertises |
//! | `planning` | whether planning runs go through the provider too (default true) |
//! | `cwdArg` | extra arguments, with `{workspace}` and `{writable_roots}` expanded (see [`ExternalProvider::extra_args`]) |
//!
//! Reading is tolerant: a file that is not JSON, an entry that is not valid, a duplicate id, or
//! a reserved id is skipped with a log line, and unknown keys are ignored. A broken registry
//! never fails a run of another provider.

pub mod acp_agent;
mod derive;
mod initialize;
mod parse;
mod store;
mod warnings;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub use self::derive::{identity, unique_id};
pub use self::initialize::{INITIALIZE_WAIT, Initialized, initialize};
pub use self::parse::{Loaded, load_from, parse_entries};
pub use self::store::{ids_in, remove, upsert, write_atomic};
pub use self::warnings::{
    AUTO_APPROVE_PATTERNS, auto_approve_args, auto_approve_message, auto_approve_message_in,
    warnings_in,
};

/// The file name inside the data area.
pub const FILE_NAME: &str = "providers.json";
/// The prefix of a provider's name as the scheduler string and as the agent tool.
pub const TOOL_PREFIX: &str = "external:";
/// Ids the board uses for its own providers.
pub const RESERVED_IDS: [&str; 2] = ["codex", "claude-code"];

/// How a session of the provider is reopened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeMode {
    /// Whatever `initialize` advertises: `session/resume`, else `session/load`, else new.
    Advertised,
    /// Always `session/resume`.
    Resume,
    /// Always `session/load`.
    Load,
    /// Never reopen: a new session each time.
    Never,
}

impl ResumeMode {
    /// The spelling in the file; `None` for the default, which the file leaves out.
    pub fn as_str(self) -> Option<&'static str> {
        match self {
            Self::Advertised => None,
            Self::Resume => Some("resume"),
            Self::Load => Some("load"),
            Self::Never => Some("none"),
        }
    }
}

/// One registered provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternalProvider {
    pub id: String,
    pub label: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub resume: ResumeMode,
    pub planning: bool,
    pub cwd_arg: Vec<String>,
}

impl ExternalProvider {
    /// The agent tool value and scheduler string: `external:<id>`.
    pub fn tool(&self) -> String {
        format!("{TOOL_PREFIX}{}", self.id)
    }

    /// The arguments `cwdArg` adds for a run in `workspace`. `{workspace}` is replaced by the
    /// workspace path. When an element holds `{writable_roots}`, the whole list is repeated once
    /// for each writable root with the placeholder replaced by that root (nothing when there is
    /// no root); a list without it is added once.
    pub fn extra_args(&self, workspace: &Path, writable_roots: &[PathBuf]) -> Vec<String> {
        let workspace = workspace.to_string_lossy();
        let expand = |root: Option<&Path>| -> Vec<String> {
            self.cwd_arg
                .iter()
                .map(|arg| {
                    let arg = arg.replace("{workspace}", &workspace);
                    match root {
                        Some(root) => arg.replace("{writable_roots}", &root.to_string_lossy()),
                        None => arg,
                    }
                })
                .collect()
        };
        if self.cwd_arg.iter().any(|a| a.contains("{writable_roots}")) {
            writable_roots
                .iter()
                .flat_map(|root| expand(Some(root)))
                .collect()
        } else {
            expand(None)
        }
    }
}

/// The address of the registry of the data area `data_dir`. The registry itself is the
/// `providers` row of `app_documents` in that data area's `agboard.db`; the path only names
/// the data area (its parent) and the registry in messages.
pub fn path_in(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE_NAME)
}

/// The row of `app_documents` that holds the registry.
pub(crate) const ROW: &str = "providers";

/// The database of the data area that the registry address `path` names.
fn database_of(path: &Path) -> PathBuf {
    crate::foundation::database::documents::database_in(
        path.parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new(".")),
    )
}

/// The registry's text, or `None` when there is none. A data area without a database has no
/// registry; reading never creates the database.
fn registry_text(
    path: &Path,
) -> Result<Option<String>, crate::foundation::database::DatabaseError> {
    let database = database_of(path);
    if !database.exists() {
        return Ok(None);
    }
    crate::foundation::database::documents::read(&database, ROW)
}

/// The registry next to a shared folder (`<data dir>/shared`): its parent holds `agboard.db`.
pub fn path_near(shared: &Path) -> PathBuf {
    shared
        .parent()
        .map_or_else(|| PathBuf::from(FILE_NAME), path_in)
}

/// The registered providers of the data area `data_dir`; problems are logged, never raised.
pub fn registered(data_dir: &Path) -> Vec<ExternalProvider> {
    load_from(&path_in(data_dir)).providers
}

/// The registered providers of the process's own data area. Empty when it cannot be found.
pub fn registered_here() -> Vec<ExternalProvider> {
    crate::paths::data_dir()
        .map(|dir| registered(&dir))
        .unwrap_or_default()
}

/// One provider of the process's own data area.
pub fn find_here(id: &str) -> Option<ExternalProvider> {
    registered_here().into_iter().find(|p| p.id == id)
}

/// Whether `id` is a valid slug: 1 to 32 characters of `a-z`, `0-9`, `-` and `_`, starting with
/// a letter or a digit.
pub fn is_slug(id: &str) -> bool {
    id.chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id.len() <= 32
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests;
