//! A launch request for the tests of the drivers.

use std::path::PathBuf;

use super::{AttemptId, Claim, LaunchRequest, Provider, SessionId, SessionPhase, WorkId};

pub(super) fn request(
    provider: Provider,
    phase: SessionPhase,
    native_id: Option<&str>,
) -> LaunchRequest {
    LaunchRequest {
        claim: Claim {
            work_id: WorkId(1),
            session_id: SessionId(1),
            attempt_id: AttemptId(1),
            epoch: 1,
            phase,
            provider,
            workspace: PathBuf::from("/ws"),
            contract_id: None,
            native_id: native_id.map(str::to_owned),
        },
        contract_document: None,
        is_direct_execution: false,
        connection_secret: None,
    }
}
