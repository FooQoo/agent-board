//! The secret that lets the `agboard` command on this computer make the few board writes only the
//! server can do, such as starting the planning of a request (`message send --plan`).
//!
//! Each `serve` makes a new secret, keeps it in memory, and writes it to `cli-secret` in the
//! data area with mode 0600, so only the user who runs the board can read it. The command sends
//! it in the `X-Agboard-Cli` header; the write guard accepts it only on the routes of
//! `api::cli_scope`. The file is removed when the server stops.

use std::io::Write;
use std::path::{Path, PathBuf};

/// The header the secret travels in.
pub(crate) const HEADER: &str = crate::header_name!("cli");

/// The file in the data area that holds the running server's secret.
const FILE: &str = "cli-secret";

fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE)
}

/// Write the secret to the data area, readable by its owner only. The file is written whole
/// under a temporary name, then put in place.
pub(crate) fn publish(data_dir: &Path, secret: &str) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::create_dir_all(data_dir)?;
    let temp = data_dir.join(format!(".{FILE}.{}", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let written = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)?;
        file.write_all(secret.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temp, path(data_dir))
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

/// The secret of the server that runs on this data area, if one wrote it.
pub(crate) fn read(data_dir: &Path) -> Option<String> {
    std::fs::read_to_string(path(data_dir))
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

/// Remove the file if it still holds `secret`: a newer server's file is left alone.
pub(crate) fn remove_of(data_dir: &Path, secret: &str) {
    if read(data_dir).as_deref() == Some(secret) {
        let _ = std::fs::remove_file(path(data_dir));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn the_secret_is_private_and_only_its_own_server_removes_it() {
        let dir = tempfile::tempdir().unwrap();
        publish(dir.path(), "first").unwrap();
        let mode = std::fs::metadata(path(dir.path()))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(read(dir.path()).as_deref(), Some("first"));

        publish(dir.path(), "second").unwrap();
        remove_of(dir.path(), "first");
        assert_eq!(read(dir.path()).as_deref(), Some("second"));
        remove_of(dir.path(), "second");
        assert_eq!(read(dir.path()), None);
    }
}
