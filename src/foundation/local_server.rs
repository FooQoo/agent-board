//! What the local server and the commands that reach it share: the header a waiting command
//! sends, and telling a refusal by the OS or a sandbox from a port that nothing listens on.

use std::io;

/// The header a command that waits sends with its stream request, so that its
/// stream is not taken for a board page in a browser.
pub(crate) const WAITING_COMMAND_HEADER: &str = crate::header_name!("wait");

/// The kind of a failure to listen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BindFailure {
    InUse,
    Denied,
    Other,
}

/// Sort a failure to listen by the reason the OS gave.
pub(crate) fn classify(error: &io::Error) -> BindFailure {
    let raw = error.raw_os_error();
    if error.kind() == io::ErrorKind::AddrInUse || raw == Some(libc::EADDRINUSE) {
        BindFailure::InUse
    } else if error.kind() == io::ErrorKind::PermissionDenied
        || raw == Some(libc::EACCES)
        || raw == Some(libc::EPERM)
    {
        BindFailure::Denied
    } else {
        BindFailure::Other
    }
}

/// Whether a failed connection to 127.0.0.1 was refused by the OS or a sandbox,
/// rather than by a port that nothing listens on.
pub(crate) fn is_denied(error: &io::Error) -> bool {
    classify(error) == BindFailure::Denied
}
