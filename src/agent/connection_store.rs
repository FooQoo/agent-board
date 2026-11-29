//! Where a session finds the secret of its connection.
//!
//! A session the board starts gets its secret in `AGPJ_CONNECTION_SECRET`. The secret is never
//! printed and never written to a shared file.

/// The environment variable that carries the secret of a session the board launched.
pub(crate) const SECRET_ENV: &str = "AGPJ_CONNECTION_SECRET";

/// The secret of this process's session, if the board gave it one.
pub(crate) fn load_secret() -> Option<String> {
    std::env::var(SECRET_ENV)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}
