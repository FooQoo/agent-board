//! What the local server and the commands that reach it share: the header a waiting command
//! sends, and telling a refusal by the OS or a sandbox from a port that nothing listens on.

use std::io;

/// The header a command that waits sends with its stream request, so that its
/// stream is not taken for a board page in a browser.
pub(crate) const WAITING_COMMAND_HEADER: &str = crate::header_name!("wait");

/// The route `agboard lamp hook` posts the Lamp events of an agent's chat to.
pub(crate) const LAMP_EVENTS_PATH: &str = "/api/lamp/events";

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
    if error.kind() == io::ErrorKind::AddrInUse || raw.is_some_and(|code| IN_USE.contains(&code)) {
        BindFailure::InUse
    } else if error.kind() == io::ErrorKind::PermissionDenied
        || raw.is_some_and(|code| DENIED.contains(&code))
    {
        BindFailure::Denied
    } else {
        BindFailure::Other
    }
}

#[cfg(unix)]
const IN_USE: &[i32] = &[libc::EADDRINUSE];
#[cfg(unix)]
const DENIED: &[i32] = &[libc::EACCES, libc::EPERM];
/// WSAEADDRINUSE, and WSAEACCES, which Windows gives for a port another program holds
/// exclusively or the system reserved. Either way another port can be used.
#[cfg(windows)]
const IN_USE: &[i32] = &[10048, 10013];
#[cfg(windows)]
const DENIED: &[i32] = &[];

/// Whether a failed connection to 127.0.0.1 was refused by the OS or a sandbox,
/// rather than by a port that nothing listens on.
pub(crate) fn is_denied(error: &io::Error) -> bool {
    classify(error) == BindFailure::Denied
}
