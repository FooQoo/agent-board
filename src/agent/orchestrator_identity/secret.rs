//! The secret a chat keeps in a private file named after its process.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::{Identity, SECRET_PREFIX, digest_hex, new_secret};
use crate::error::{CliError, FileAction};
use crate::runtime::scheduler::process::{self, Inspected};

/// Where the secrets of orchestrator chats are kept, under the data area.
const SECRETS_DIR: &str = "orchestrator-secrets";

fn secret_path(data_dir: &Path, identity: &Identity) -> PathBuf {
    secret_path_of(data_dir, identity.pid, &identity.fingerprint)
}

fn secret_path_of(data_dir: &Path, pid: u32, fingerprint: &str) -> PathBuf {
    let hash = digest_hex(fingerprint);
    data_dir
        .join(SECRETS_DIR)
        .join(format!("{pid}-{}", &hash[..16]))
}

/// Forget the secret of the chat with this process id and fingerprint, as the board does when
/// it ends the chat's connection.
pub(crate) fn remove_secret_of(data_dir: &Path, pid: u32, fingerprint: &str) {
    let _ = std::fs::remove_file(secret_path_of(data_dir, pid, fingerprint));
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

/// The secret this chat kept earlier, if it kept one. An empty or foreign file is no secret.
pub(crate) fn load_secret(data_dir: &Path, identity: &Identity) -> Option<String> {
    std::fs::read_to_string(secret_path(data_dir, identity))
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| text.starts_with(SECRET_PREFIX))
}

/// The secret of this chat: the one kept earlier, or a new one saved for next time with mode
/// 0600 in a folder only the user can open. The file appears whole or not at all.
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
    publish(&dir, &path, &secret).map_err(|error| write_error(&path, error))?;
    // Another command of the same chat may have saved one first: that one wins.
    load_secret(data_dir, identity).ok_or_else(|| write_error(&path, "The secret was not saved."))
}

/// Write the secret to a temporary file of the folder, then put it in place. A secret that is
/// already in place stays; an empty or broken file is replaced.
fn publish(dir: &Path, path: &Path, secret: &str) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let temp = dir.join(format!(".tmp-{}", &secret[secret.len() - 12..]));
    let written = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)?;
        file.write_all(secret.as_bytes())?;
        file.sync_all()
    })();
    if let Err(error) = written {
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    let placed = match std::fs::hard_link(&temp, path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let kept = std::fs::read_to_string(path)
                .is_ok_and(|text| text.trim().starts_with(SECRET_PREFIX));
            if kept {
                Ok(())
            } else {
                std::fs::rename(&temp, path)
            }
        }
        Err(error) => Err(error),
    };
    let _ = std::fs::remove_file(&temp);
    placed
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

/// Remove the secrets of chats whose process is gone.
fn remove_dead(dir: &Path) {
    remove_dead_with(dir, &process::inspect);
}

/// Remove the secrets of chats that are definitely gone, judged by `inspect`. A process counts
/// as gone only when another process has its id (the fingerprints differ), it has exited, or it
/// cannot be found while the first process of the system can: a process table that cannot be
/// read at all (the `ps` command failing) proves nothing, and then no secret is removed.
fn remove_dead_with(dir: &Path, inspect: &dyn Fn(u32) -> Option<Inspected>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let table_works = inspect(1).is_some();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((pid, hash)) = name
            .split_once('-')
            .and_then(|(pid, hash)| Some((pid.parse::<u32>().ok()?, hash)))
        else {
            continue;
        };
        let gone = match inspect(pid) {
            Some(found) => found.zombie || digest_hex(&found.fingerprint)[..16] != *hash,
            None => table_works,
        };
        if gone {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(pid: u32, start: &str) -> Inspected {
        Inspected {
            fingerprint: format!("{pid}:{start}"),
            zombie: false,
        }
    }

    fn secret_file(dir: &Path, pid: u32, start: &str) -> PathBuf {
        let hash = digest_hex(&format!("{pid}:{start}"));
        let path = dir.join(format!("{pid}-{}", &hash[..16]));
        std::fs::write(&path, "orch_x").unwrap();
        path
    }

    #[test]
    fn a_failing_process_table_removes_no_secret() {
        let dir = tempfile::tempdir().unwrap();
        let kept = secret_file(dir.path(), 4000, "a");
        remove_dead_with(dir.path(), &|_| None);
        assert!(kept.exists());
    }

    #[test]
    fn only_a_definitely_dead_process_loses_its_secret() {
        let dir = tempfile::tempdir().unwrap();
        let alive = secret_file(dir.path(), 4001, "a");
        let reused = secret_file(dir.path(), 4002, "old");
        let gone = secret_file(dir.path(), 4003, "a");
        let table = |pid: u32| match pid {
            1 => Some(found(1, "boot")),
            4001 => Some(found(4001, "a")),
            4002 => Some(found(4002, "new")),
            _ => None,
        };
        remove_dead_with(dir.path(), &table);
        assert!(alive.exists() && !reused.exists() && !gone.exists());
    }
}
