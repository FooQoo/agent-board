//! Where a session finds the secret of its connection.
//!
//! A session the board starts gets its secret in `AGBOARD_CONNECTION_SECRET`. The secret is never
//! printed and never written to a shared file.

/// The environment variable that carries the secret of a session the board launched.
pub(crate) const SECRET_ENV: &str = crate::env_name!("CONNECTION_SECRET");

/// The secret of this process's session, if the board gave it one.
pub(crate) fn load_secret() -> Option<String> {
    std::env::var(SECRET_ENV)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// The secret a session writes cards with: the one the board gave it, or else the one an
/// approved orchestrator chat kept for itself (found from its process, never from a shared
/// file). A refusal check that must see only the board's own sessions uses [`load_secret`].
pub(crate) fn load_write_secret() -> Option<String> {
    load_secret().or_else(|| {
        let (identity, _) = super::orchestrator_identity::detect().ok()?;
        let dir = crate::paths::data_dir().ok()?;
        super::orchestrator_identity::load_secret(&dir, &identity)
    })
}
