//! The one failure body that the server answers and `agboard --json` prints:
//! `{"error":{"code","message","reason"}}`.

use serde_json::{Value, json};

use super::CliError;

/// The `error` object of a failure: its code, what failed, and why.
pub fn error_detail(code: &str, message: &str, reason: &str) -> Value {
    json!({"code": code, "message": message, "reason": reason})
}

/// The whole failure body: `{"error":{"code","message","reason"}}`.
pub fn error_body(code: &str, message: &str, reason: &str) -> Value {
    json!({"error": error_detail(code, message, reason)})
}

impl CliError {
    /// The error's `error` object.
    pub fn detail(&self) -> Value {
        error_detail(self.code(), &self.message(), &self.reason())
    }

    /// The error's failure body.
    pub fn body(&self) -> Value {
        error_body(self.code(), &self.message(), &self.reason())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_holds_the_code_the_message_and_the_reason() {
        let error = CliError::Refused {
            reason: "This task is already running.".into(),
        };
        assert_eq!(
            error.body(),
            json!({"error": {
                "code": "conflict",
                "message": "the request was refused.",
                "reason": "This task is already running.",
            }})
        );
        assert_eq!(error.body()["error"], error.detail());
    }
}
