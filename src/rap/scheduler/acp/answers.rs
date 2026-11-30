//! The reply to one `session/request_permission`: the policy's verdict, as the option of the
//! kind the adapter offered, and a denied tool recorded on the run.

use agent_client_protocol::v1::schema::{
    PermissionOptionKind, RequestPermissionOutcome, RequestPermissionRequest,
    RequestPermissionResponse, SelectedPermissionOutcome,
};
use serde_json::Value;

use super::policy::{Kind, Verdict, decide};
use crate::rap::SessionPhase;
use crate::rap::scheduler::output::Observed;

/// The adapter's own name for the tool (`_meta.claudeCode.toolName`), when it gives one.
fn tool_name(meta: Option<&serde_json::Map<String, Value>>) -> Option<String> {
    meta?
        .get("claudeCode")?
        .get("toolName")?
        .as_str()
        .map(str::to_owned)
}

/// Answer `request` for a session in `phase`. The adapter's options are chosen by kind, never
/// by position or name; a request with no option of the wanted kind is cancelled.
pub(super) fn answer(
    phase: SessionPhase,
    observed: &Observed,
    request: &RequestPermissionRequest,
) -> RequestPermissionResponse {
    let fields = &request.tool_call.fields;
    let kind = serde_json::to_value(fields.kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned));
    let verdict = decide(
        phase,
        Kind::parse(kind.as_deref()),
        fields.raw_input.as_ref(),
        fields.title.as_deref(),
        tool_name(request.tool_call.meta.as_ref()).as_deref(),
    );
    let wanted: &[PermissionOptionKind] = match &verdict {
        Verdict::Allow => &[
            PermissionOptionKind::AllowOnce,
            PermissionOptionKind::AllowAlways,
        ],
        Verdict::Deny(_) => &[
            PermissionOptionKind::RejectOnce,
            PermissionOptionKind::RejectAlways,
        ],
    };
    if let Verdict::Deny(name) = &verdict {
        let mut tools = observed
            .denied_tools
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if !tools.contains(name) {
            tools.push(name.clone());
        }
    }
    let chosen = wanted.iter().find_map(|kind| {
        request
            .options
            .iter()
            .find(|option| option.kind == *kind)
            .map(|option| option.option_id.clone())
    });
    let outcome = chosen.map_or(RequestPermissionOutcome::Cancelled, |id| {
        RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(id))
    });
    RequestPermissionResponse::new(outcome)
}
