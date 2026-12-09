//! The board's write leases (`foundation::database::lease`): one per project, and one for the
//! folder bindings. An operation takes the lease before it reads the latest state and keeps it
//! through the save, so a concurrent operation on the same project waits instead of saving over
//! what this one saved. A lease that another writer keeps longer than [`WRITE_LOCK_WAIT`] makes
//! the operation fail with `database_busy`, and nothing is changed.

use std::path::Path;

use super::{io, layout, records};
use crate::error::CliError;
use crate::foundation::database::lease::{self, Lease};
use crate::foundation::lock::WRITE_LOCK_WAIT;

/// A held lease; dropping it lets the next writer in.
pub type WriteLease = Lease;

/// The lease of the project in the folder `project_dir`.
pub fn project(project_dir: &Path) -> Result<WriteLease, CliError> {
    let Some((shared, id)) = records::locate(project_dir) else {
        return Err(io::write_error(
            &project_dir.display().to_string(),
            "Not a project folder.",
        ));
    };
    take(&layout::database_file(shared), &format!("project/{id}"))
}

/// The lease named `key` in the database at `database`.
pub fn take(database: &Path, key: &str) -> Result<WriteLease, CliError> {
    lease::acquire(database, key, WRITE_LOCK_WAIT).map_err(CliError::from)
}
