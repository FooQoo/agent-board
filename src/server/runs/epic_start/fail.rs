//! Why the run of an epic did not start.

use crate::error::CliError;
use crate::system::store::RuntimeError;

/// Why the epic's run did not start.
#[derive(Debug)]
pub(crate) enum StartFail {
    Cli(CliError),
    Runtime(RuntimeError),
    /// The epic cannot run now; the reason is for the person.
    Refused(String),
}

impl From<CliError> for StartFail {
    fn from(error: CliError) -> Self {
        StartFail::Cli(error)
    }
}

impl From<RuntimeError> for StartFail {
    fn from(error: RuntimeError) -> Self {
        StartFail::Runtime(error)
    }
}

pub(super) fn refused(reason: impl Into<String>) -> StartFail {
    StartFail::Refused(reason.into())
}
