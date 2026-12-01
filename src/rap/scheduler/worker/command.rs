//! The command a child is started with: the plan run of a request, a live session, or the
//! usual one-shot run.

use super::CliProviderAdapter;
use crate::rap::scheduler::LaunchRequest;
use crate::rap::scheduler::driver::{LaunchMode, LiveDriver, runs_live, select};
use crate::rap::scheduler::providers::ProviderCommand;

/// How a child is started: its command, whether it keeps stdin open for messages, and the
/// driver that reads its output and opens its live channel.
pub(super) struct Launch {
    pub(super) command: ProviderCommand,
    pub(super) live: bool,
    /// The launch is an ACP session without being a live one (a one-shot or planning run of
    /// our own agent): the child keeps its stdin for the session, which ends after its prompt.
    pub(super) session: bool,
    pub(super) env: Vec<(String, String)>,
    pub(super) driver: &'static dyn LiveDriver,
    /// Why the provider's own driver runs although the ACP driver was the choice.
    pub(super) fallback: Option<String>,
    /// The first message, when it is not the one the caller made: an external provider is
    /// given the brief of a request's planning run as its message.
    pub(super) prompt: Option<String>,
}

impl CliProviderAdapter {
    /// What to start for `request`. The plan run of a request is never live.
    pub(super) fn launch(&self, request: &LaunchRequest, prompt: &str) -> Launch {
        let claim = &request.claim;
        let brief = self.request_plan_brief(claim);
        let external = claim.provider.external().is_some();
        let mode = match (&brief, &self.data_dir) {
            (Some(_), _) if external && self.hub.is_some() => LaunchMode::Live,
            (Some(brief), Some(data_dir)) => LaunchMode::RequestPlan { brief, data_dir },
            _ if runs_live(self.hub.is_some(), claim.phase, claim.provider) => LaunchMode::Live,
            _ => LaunchMode::OneShot { prompt },
        };
        let resumed = claim
            .native_id
            .as_deref()
            .map(|id| (self.log_dir.as_path(), id));
        let selected = select(claim.provider, claim.phase, &mode, resumed);
        let driver = selected.driver;
        Launch {
            command: driver.command(request, &mode),
            live: mode.is_live(),
            session: selected.session,
            env: driver.env(request),
            driver,
            fallback: selected.fallback,
            prompt: brief.filter(|_| external || selected.session),
        }
    }
}

/// Record in the attempt's log why the provider's own driver runs instead of ACP. The line is
/// first in the file, before the child's own output; the readers of a native log skip lines
/// that are not their JSON.
pub(super) fn note_fallback(out: &mut std::fs::File, fallback: Option<&str>) {
    use std::io::Write;
    if let Some(reason) = fallback {
        let _ = writeln!(out, "rap-driver: fallback because {reason}");
    }
}

#[cfg(test)]
mod tests {
    use super::note_fallback;

    #[test]
    fn the_fallback_reason_is_the_first_line_of_the_log() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("attempt-1.jsonl");
        let mut out = std::fs::File::create(&path).unwrap();
        note_fallback(&mut out, None);
        note_fallback(&mut out, Some("the ACP adapter was not found"));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "rap-driver: fallback because the ACP adapter was not found\n"
        );
    }
}
