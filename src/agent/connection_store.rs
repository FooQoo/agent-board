//! The secret a session writes cards with.
//!
//! The secret of a session the board launched, and the file an orchestrator chat keeps its own
//! in, are in `crate::business::store::session_secret`.

use crate::business::store::session_secret::load_secret;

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
