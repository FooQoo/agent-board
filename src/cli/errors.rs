//! Showing a [`CliError`] on standard error.

use super::output::render_json;
use crate::error::CliError;

/// The error as shown to a human: `Error:` and `Reason:` lines.
pub fn human(error: &CliError) -> String {
    format!("Error: {}\nReason: {}\n", error.message(), error.reason())
}

/// The error as one line of JSON: the same body the server answers with
/// ([`CliError::body`]).
pub fn json(error: &CliError) -> String {
    format!("{}\n", render_json(&error.body()))
}
