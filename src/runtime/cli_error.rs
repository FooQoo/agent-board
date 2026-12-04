//! The one conversion from a [`RuntimeError`] to a [`CliError`], so a failure of the run store
//! reaches a caller in the same body and with the same status as every other failure.

use super::RuntimeError;
use crate::error::CliError;

impl From<RuntimeError> for CliError {
    /// A missing record is not found, a malformed request is invalid, a change the state does
    /// not allow is refused, and anything else is a failure of the server. The reason keeps the
    /// runtime's own words.
    fn from(error: RuntimeError) -> Self {
        let reason = error.to_string();
        match error {
            RuntimeError::NotFound(_) => CliError::RecordNotFound { reason },
            RuntimeError::InvalidInput(_) => CliError::RequestInvalid { reason },
            RuntimeError::Conflict(_)
            | RuntimeError::CompletionBlocked(_)
            | RuntimeError::DocumentIntegrity(_) => CliError::Refused { reason },
            RuntimeError::Database(_)
            | RuntimeError::Io(_)
            | RuntimeError::ForeignDatabase
            | RuntimeError::NewerSchema(_) => CliError::ServerFailed { reason },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_runtime_failure_gets_its_code() {
        let code = |error: RuntimeError| CliError::from(error).code();
        assert_eq!(code(RuntimeError::NotFound("work")), "not_found");
        assert_eq!(code(RuntimeError::InvalidInput("bad")), "invalid_request");
        assert_eq!(code(RuntimeError::Conflict("run")), "conflict");
        assert_eq!(code(RuntimeError::ForeignDatabase), "internal_error");
        let error = CliError::from(RuntimeError::NotFound("work"));
        assert_eq!(error.reason(), "Agent Board work was not found");
    }
}
